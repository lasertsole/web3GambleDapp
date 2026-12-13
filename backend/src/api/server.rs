use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::thread;

use crate::api::json::{json_error, json_ok, string_field, u32_field};
use crate::api::state::{join_room, player_action, room_snapshot, start_game, subscribe, AppState};
use crate::api::ws::{close_frame, text_frame, websocket_accept};

struct Request {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: String,
}

pub fn run_server(addr: &str) -> std::io::Result<()> {
    let listener = TcpListener::bind(addr)?;
    let state = Arc::new(AppState::new());
    println!("Anon-style game API listening on http://{}", addr);

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let state = state.clone();
                thread::spawn(move || handle_connection(stream, state));
            }
            Err(error) => eprintln!("accept failed: {}", error),
        }
    }
    Ok(())
}

fn handle_connection(mut stream: TcpStream, state: Arc<AppState>) {
    let request = match read_request(&mut stream) {
        Ok(request) => request,
        Err(error) => {
            write_http(
                &mut stream,
                400,
                "Bad Request",
                &json_error("bad_request", &error),
            );
            return;
        }
    };

    if request.path.ends_with("/stream") && request.method == "GET" {
        if let Some(room_id) = room_id_from_path(&request.path) {
            if let Some(room) = state.get_room(&room_id) {
                handle_websocket(stream, request, room);
                return;
            }
        }
        write_http(
            &mut stream,
            404,
            "Not Found",
            &json_error("not_found", "room not found"),
        );
        return;
    }

    let (status, reason, body) = route(&request, &state);
    write_http(&mut stream, status, reason, &body);
}

fn read_request(stream: &mut TcpStream) -> Result<Request, String> {
    let mut buffer = Vec::new();
    let mut byte = [0u8; 1];
    while !buffer.ends_with(b"\r\n\r\n") {
        let read = stream.read(&mut byte).map_err(|e| e.to_string())?;
        if read == 0 {
            return Err("empty request".to_string());
        }
        buffer.push(byte[0]);
        if buffer.len() > 1_048_576 {
            return Err("headers too large".to_string());
        }
    }

    let header_text = String::from_utf8_lossy(&buffer).to_string();
    let mut lines = header_text.split("\r\n");
    let request_line = lines.next().ok_or("missing request line")?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().ok_or("missing method")?.to_string();
    let path = parts.next().ok_or("missing path")?.to_string();

    let mut headers = HashMap::new();
    for line in lines {
        if line.is_empty() {
            break;
        }
        if let Some((key, value)) = line.split_once(':') {
            headers.insert(key.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }

    let content_length = headers
        .get("content-length")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0);
    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        stream.read_exact(&mut body).map_err(|e| e.to_string())?;
    }

    Ok(Request {
        method,
        path,
        headers,
        body: String::from_utf8_lossy(&body).to_string(),
    })
}

fn route(request: &Request, state: &Arc<AppState>) -> (u16, &'static str, String) {
    match (request.method.as_str(), request.path.as_str()) {
        ("POST", "/rooms") => {
            let game = string_field(&request.body, "game").unwrap_or_else(|| "compare_high".into());
            let buy_in = u32_field(&request.body, "buy_in").unwrap_or(10);
            match state.create_room(&game, buy_in) {
                Ok(room) => (200, "OK", json_ok(&format!("\"room_id\":\"{}\"", room.id))),
                Err(error) => (400, "Bad Request", json_error("bad_game", &error)),
            }
        }
        ("GET", path) if path.starts_with("/rooms/") => {
            let (path_only, query) = path.split_once('?').unwrap_or((path, ""));
            let room_id = path_only.trim_start_matches("/rooms/");
            // 可选 ?player_id=N：只返回该玩家自己的手牌，不泄露对手底牌。
            let viewer = query
                .split('&')
                .find_map(|pair| pair.strip_prefix("player_id="))
                .and_then(|value| value.parse::<u32>().ok());
            match state.get_room(room_id) {
                Some(room) => (200, "OK", room_snapshot(&room, viewer)),
                None => (404, "Not Found", json_error("not_found", "room not found")),
            }
        }
        ("POST", path) if path.ends_with("/join") => {
            let room_id = room_id_from_path(path).unwrap_or_default();
            match state.get_room(&room_id) {
                None => (404, "Not Found", json_error("not_found", "room not found")),
                Some(room) => {
                    let player_id = u32_field(&request.body, "player_id").unwrap_or(0);
                    let name =
                        string_field(&request.body, "name").unwrap_or_else(|| "Player".into());
                    match join_room(&room, player_id, &name) {
                        Ok(()) => (200, "OK", json_ok("")),
                        Err(error) => (400, "Bad Request", json_error("join_failed", &error)),
                    }
                }
            }
        }
        ("POST", path) if path.ends_with("/start") => {
            let room_id = room_id_from_path(path).unwrap_or_default();
            match state.get_room(&room_id) {
                None => (404, "Not Found", json_error("not_found", "room not found")),
                Some(room) => match start_game(&room) {
                    Ok(()) => (200, "OK", json_ok("")),
                    Err(error) => (400, "Bad Request", json_error("start_failed", &error)),
                },
            }
        }
        ("POST", path) if path.ends_with("/action") => {
            let room_id = room_id_from_path(path).unwrap_or_default();
            match state.get_room(&room_id) {
                None => (404, "Not Found", json_error("not_found", "room not found")),
                Some(room) => {
                    let player_id = u32_field(&request.body, "player_id").unwrap_or(0);
                    let action =
                        string_field(&request.body, "action").unwrap_or_else(|| "call".into());
                    let amount = u32_field(&request.body, "amount");
                    match player_action(&room, player_id, &action, amount) {
                        Ok(()) => (200, "OK", json_ok("")),
                        Err(error) => (400, "Bad Request", json_error("action_failed", &error)),
                    }
                }
            }
        }
        _ => (404, "Not Found", json_error("not_found", "unknown route")),
    }
}

fn room_id_from_path(path: &str) -> Option<String> {
    let rest = path.strip_prefix("/rooms/")?;
    Some(
        rest.trim_end_matches("/join")
            .trim_end_matches("/start")
            .trim_end_matches("/action")
            .trim_end_matches("/stream")
            .to_string(),
    )
}

fn write_http(stream: &mut TcpStream, status: u16, reason: &str, body: &str) {
    let response = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n{}",
        status,
        reason,
        body.as_bytes().len(),
        body
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

fn handle_websocket(stream: TcpStream, request: Request, room: Arc<crate::api::state::Room>) {
    let key = match request.headers.get("sec-websocket-key") {
        Some(key) => key.clone(),
        None => {
            let mut stream = stream;
            write_http(
                &mut stream,
                400,
                "Bad Request",
                &json_error("ws", "missing Sec-WebSocket-Key"),
            );
            return;
        }
    };

    let accept = websocket_accept(&key);
    let handshake = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
        accept
    );

    let mut writer = match stream.try_clone() {
        Ok(writer) => writer,
        Err(_) => return,
    };
    if writer.write_all(handshake.as_bytes()).is_err() {
        return;
    }

    let (tx, rx): (Sender<String>, _) = channel();
    subscribe(&room, tx);

    thread::spawn(move || {
        for message in rx {
            if writer.write_all(&text_frame(&message)).is_err() {
                break;
            }
            let _ = writer.flush();
        }
        let _ = writer.write_all(&close_frame());
    });

    let mut reader = stream;
    let mut buffer = [0u8; 1024];
    while reader.read(&mut buffer).unwrap_or(0) > 0 {}
}
