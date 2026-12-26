//! WebSocket bridge — exposes serial data and consonance events via WebSocket.

use base64::Engine;
use futures_util::{SinkExt, StreamExt};
use std::sync::Arc;
use tokio_tungstenite::accept_hdr_async_with_config;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::StatusCode;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::Message;

use crate::multiplexer::Multiplexer;
use crate::protocol::MuxMessage;

/// Browser pages may connect only from this machine, or from the same IP
/// address that the request names. Programs that send no Origin are accepted.
pub fn origin_allowed(origin: Option<&str>, host: Option<&str>) -> bool {
    let Some(origin) = origin else {
        return true;
    };
    let Some((_, authority)) = origin.split_once("://") else {
        return false;
    };
    let name = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(""),
        None => authority.split(':').next().unwrap_or(""),
    };
    if name == "localhost" {
        return true;
    }
    match name.parse::<std::net::IpAddr>() {
        Ok(ip) => ip.is_loopback() || host == Some(authority),
        Err(_) => false,
    }
}

/// The answer to a client message: this bridge only reads the serial port.
pub(crate) const READ_ONLY: &str = "not supported: this bridge is read-only";

/// Handle a single WebSocket client connection.
pub async fn handle_ws_client(
    ws_stream: tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>,
    mux: Arc<Multiplexer>,
    alias: String,
) {
    let (mut ws_sender, mut ws_receiver) = ws_stream.split();

    // Send hello
    let hello = MuxMessage::HelloAck {
        alias: alias.clone(),
        device: mux.device.clone(),
        baud: mux.baud,
        transport: "serial".to_string(),
    };
    let hello_json = serde_json::to_string(&hello).unwrap();
    let _ = ws_sender.send(Message::Text(hello_json)).await;

    // Send history
    let history = mux.get_history();
    let hist_msg = MuxMessage::History { lines: history };
    let hist_json = serde_json::to_string(&hist_msg).unwrap();
    let _ = ws_sender.send(Message::Text(hist_json)).await;

    mux.add_client();

    // Subscribe to data streams
    let mut output_rx = mux.subscribe_output();
    let mut consonance_rx = mux.subscribe_consonance();

    // Main loop: forward data to WebSocket client
    loop {
        tokio::select! {
            result = output_rx.recv() => {
                match result {
                    Ok(data) => {
                        let b64 = base64::engine::general_purpose::STANDARD.encode(&data);
                        let msg = MuxMessage::Output { data: b64 };
                        let json = serde_json::to_string(&msg).unwrap();
                        if ws_sender.send(Message::Text(json)).await.is_err() {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                        tracing::warn!("WS client lagged {} messages", n);
                    }
                    Err(_) => break,
                }
            }

            result = consonance_rx.recv() => {
                match result {
                    Ok(evt) => {
                        let msg = MuxMessage::ConsonanceEvent {
                            timestamp_ns: evt.timestamp_ns,
                            frequency: evt.frequency,
                            lattice_a: evt.lattice_a,
                            lattice_b: evt.lattice_b,
                            lattice_c: evt.lattice_c,
                            consonance: evt.consonance,
                            voice_id: evt.voice_id,
                        };
                        let json = serde_json::to_string(&msg).unwrap();
                        if ws_sender.send(Message::Text(json)).await.is_err() {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                        tracing::warn!("WS consonance client lagged {} messages", n);
                    }
                    Err(_) => break,
                }
            }

            msg = ws_receiver.next() => {
                match msg {
                    Some(Ok(Message::Text(text))) => {
                        if matches!(
                            serde_json::from_str(&text),
                            Ok(MuxMessage::Input { .. } | MuxMessage::ConsonanceSubscribe { .. })
                        ) {
                            let msg = MuxMessage::Error { message: READ_ONLY.into() };
                            let json = serde_json::to_string(&msg).unwrap();
                            if ws_sender.send(Message::Text(json)).await.is_err() {
                                break;
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    _ => {}
                }
            }
        }
    }

    mux.remove_client();
    tracing::info!("WebSocket client disconnected from {}", alias);
}

/// Start the WebSocket server.
pub async fn serve(
    mux: Arc<Multiplexer>,
    addr: std::net::SocketAddr,
    alias: String,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("WebSocket server listening on ws://{}", addr);

    while let Ok((stream, peer)) = listener.accept().await {
        let mux = mux.clone();
        let alias = alias.clone();
        tracing::info!("WebSocket connection from {}", peer);

        tokio::spawn(async move {
            // The error type is set by tungstenite.
            #[allow(clippy::result_large_err)]
            let check = |request: &Request, response: Response| {
                let header = |name| {
                    request
                        .headers()
                        .get(name)
                        .map(|v| v.to_str().unwrap_or("?"))
                };
                if origin_allowed(header("origin"), header("host")) {
                    return Ok(response);
                }
                let mut refused = ErrorResponse::new(Some("origin not allowed".into()));
                *refused.status_mut() = StatusCode::FORBIDDEN;
                Err(refused)
            };
            let limits = WebSocketConfig {
                max_message_size: Some(64 * 1024),
                max_frame_size: Some(64 * 1024),
                ..Default::default()
            };
            match accept_hdr_async_with_config(stream, check, Some(limits)).await {
                Ok(ws_stream) => {
                    handle_ws_client(ws_stream, mux, alias).await;
                }
                Err(e) => {
                    tracing::error!("WebSocket handshake failed: {}", e);
                }
            }
        });
    }

    Ok(())
}
