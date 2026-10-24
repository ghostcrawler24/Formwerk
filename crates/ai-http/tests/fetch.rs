//! Der Lader für Links (#230) gegen einen Server auf dem eigenen Rechner (kein Netz): er
//! gibt Typ und Bytes der Seite, und lehnt Fehlerstatus und zu große Seiten ab.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;

use ai_http::HttpPageFetcher;
use ai_provider::PageFetcher;

/// A server that answers its one request with `answer` and returns its address.
fn serve(answer: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0u8; 2048];
        let _ = stream.read(&mut request);
        stream.write_all(answer.as_bytes()).unwrap();
    });
    format!("http://{address}/seite")
}

#[test]
fn a_page_comes_back_with_its_content_type_and_bytes() {
    let url = serve(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: 9\r\nConnection: close\r\n\r\n<p>Hallo<",
    );

    let page = HttpPageFetcher::new().unwrap().fetch(&url, 1024).unwrap();

    assert_eq!(page.content_type, "text/html; charset=utf-8");
    assert_eq!(page.body, b"<p>Hallo<");
}

#[test]
fn an_error_status_and_a_page_over_the_limit_are_errors() {
    let missing = serve("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    let error = HttpPageFetcher::new()
        .unwrap()
        .fetch(&missing, 1024)
        .unwrap_err();
    assert!(error.message.contains("404"), "{error}");

    let big = serve(
        "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 10\r\nConnection: close\r\n\r\n0123456789",
    );
    let error = HttpPageFetcher::new().unwrap().fetch(&big, 5).unwrap_err();
    assert!(error.message.contains("größer"), "{error}");
}
