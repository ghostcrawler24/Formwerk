//! Der Transport gegen einen Server auf dem eigenen Rechner (kein Netz): Methode, Kopfzeilen
//! und Text gehen hin, Status, Kopfzeilen (z. B. `Link` einer Seitenfolge) und Text kommen
//! zurück, auch bei einem Fehlerstatus.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::thread;

use http_transport::{HttpRequest, HttpTransport, Method, Transport};
use serde_json::json;

/// A server that answers its one request with `answer`; returns its URL and the request it
/// got, as text.
fn serve(answer: &'static str) -> (String, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (sender, received) = mpsc::channel();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0u8; 4096];
        let length = stream.read(&mut request).unwrap();
        sender
            .send(String::from_utf8_lossy(&request[..length]).into_owned())
            .unwrap();
        stream.write_all(answer.as_bytes()).unwrap();
    });
    (format!("http://{address}/repos"), received)
}

#[test]
fn a_get_sends_its_headers_and_gives_back_status_headers_and_body() {
    let (url, received) = serve(
        "HTTP/1.1 200 OK\r\nLink: <http://x/repos?page=2>; rel=\"next\"\r\nContent-Length: 2\r\nConnection: close\r\n\r\n[]",
    );

    let reply = HttpTransport::new()
        .unwrap()
        .send(&HttpRequest {
            method: Method::Get,
            url: &url,
            headers: &[
                ("authorization", "Bearer abc"),
                ("accept", "application/json"),
            ],
            body: None,
        })
        .unwrap();

    assert_eq!(reply.status, 200);
    assert_eq!(reply.body, "[]");
    assert_eq!(
        reply.header("LINK"),
        Some("<http://x/repos?page=2>; rel=\"next\"")
    );
    let request = received.recv().unwrap().to_lowercase();
    assert!(request.starts_with("get /repos"), "{request}");
    assert!(request.contains("authorization: bearer abc"), "{request}");
}

#[test]
fn a_post_with_a_body_and_an_error_status_are_answers_not_errors() {
    let (url, received) = serve(
        "HTTP/1.1 422 Unprocessable Entity\r\nContent-Length: 9\r\nConnection: close\r\n\r\n{\"m\":\"x\"}",
    );
    let body = json!({"title": "Wand"});

    let reply = HttpTransport::new()
        .unwrap()
        .send(&HttpRequest {
            method: Method::Post,
            url: &url,
            headers: &[],
            body: Some(&body),
        })
        .unwrap();

    assert_eq!(reply.status, 422);
    assert_eq!(reply.body, "{\"m\":\"x\"}");
    let request = received.recv().unwrap();
    assert!(request.starts_with("POST /repos"), "{request}");
    assert!(request.ends_with("{\"title\":\"Wand\"}"), "{request}");
}

#[test]
fn no_server_is_a_transport_error() {
    let error = HttpTransport::new()
        .unwrap()
        .send(&HttpRequest {
            method: Method::Get,
            url: "http://127.0.0.1:1/",
            headers: &[],
            body: None,
        })
        .unwrap_err();
    assert!(!error.message.is_empty());
}
