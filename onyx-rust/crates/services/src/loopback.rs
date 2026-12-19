//! خادم وعميل loopback اختباريان داخل services فقط
//! (TEAM8): إثبات بروتوكول/بوابات على مقبس حقيقي بلا
//! نشر ولا وجهة خارجية. الخادم يرتبط بـ127.0.0.1 على
//! منفذ حر يختاره النظام حصرًا (لا واجهة أخرى تُقبل
//! أصلًا في الواجهة)، والعميل يرفض أي URL غير محلي.
//! HTTP/1.1 صارم الحدود: ترويسات ≤16KiB، جسم ≤
//! [`crate::MAX_BODY_BYTES`]، `Content-Length` واحد،
//! بلا chunked، إغلاق بعد كل طلب. ليس خادم إنتاج ولا
//! بديل TLS؛ النشر الحقيقي قرار عبد الله وبنيته.

use crate::{validate_request, Request, Response, ServiceId, Transport, TransportError};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub const MAX_HEADER_BYTES: usize = 16 * 1024;
const IO_TIMEOUT: Duration = Duration::from_secs(5);

/// خادم اختباري محلي. المعالج يستقبل [`Request`] بنفس
/// شكل نقل المضيف، فيُختبر مسار Registry→نقل→خدمة كاملًا.
pub struct LoopbackServer {
    addr: SocketAddr,
    shutdown: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl LoopbackServer {
    pub fn spawn<F>(mut handler: F) -> std::io::Result<Self>
    where
        F: FnMut(&Request) -> Response + Send + 'static,
    {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        listener.set_nonblocking(true)?;
        let addr = listener.local_addr()?;
        let shutdown = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&shutdown);
        let handle = std::thread::spawn(move || {
            while !flag.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, peer)) => {
                        // دفاع إضافي: نظير غير محلي لا يُخدم.
                        if peer.ip().is_loopback() {
                            handle_connection(stream, &mut handler);
                        }
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(2));
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(Self {
            addr,
            shutdown,
            handle: Some(handle),
        })
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// أصل صالح لتهيئة Registry (`ReadyLocal`).
    pub fn origin(&self) -> String {
        format!("http://{}", self.addr)
    }

    pub fn shutdown(mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        // إيقاظ accept النائم باتصال محلي فارغ.
        let _ = TcpStream::connect_timeout(&self.addr, Duration::from_millis(200));
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for LoopbackServer {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect_timeout(&self.addr, Duration::from_millis(200));
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn read_until(stream: &mut TcpStream, needle: &[u8], cap: usize) -> Option<Vec<u8>> {
    // مهلة كلية لا لكل بايت: عميل بطيء يرسل بايتًا كل
    // أقل من مهلة القراءة كان يحجز خيط الخادم الوحيد
    // بلا حد (slowloris محلي). الآن السقف الكلي ثابت.
    let deadline = std::time::Instant::now() + IO_TIMEOUT;
    let mut buf = Vec::new();
    let mut byte = [0u8; 1];
    while buf.len() <= cap {
        let remaining = deadline.checked_duration_since(std::time::Instant::now())?;
        if remaining.is_zero() {
            return None;
        }
        let _ = stream.set_read_timeout(Some(remaining));
        match stream.read(&mut byte) {
            Ok(0) => return None,
            Ok(_) => {
                buf.push(byte[0]);
                if buf.ends_with(needle) {
                    return Some(buf);
                }
            }
            Err(_) => return None,
        }
    }
    None
}

fn write_response(stream: &mut TcpStream, response: &Response) {
    let reason = match response.status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        413 => "Payload Too Large",
        _ => "Status",
    };
    let head = format!(
        "HTTP/1.1 {} {}\r\ncontent-length: {}\r\ncontent-type: application/octet-stream\r\nconnection: close\r\n\r\n",
        response.status,
        reason,
        response.body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&response.body);
    let _ = stream.flush();
}

fn bad(status: u16) -> Response {
    Response {
        status,
        body: Vec::new(),
    }
}

fn handle_connection<F>(mut stream: TcpStream, handler: &mut F)
where
    F: FnMut(&Request) -> Response,
{
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
    let Some(head) = read_until(&mut stream, b"\r\n\r\n", MAX_HEADER_BYTES) else {
        write_response(&mut stream, &bad(400));
        return;
    };
    let Ok(head_text) = std::str::from_utf8(&head) else {
        write_response(&mut stream, &bad(400));
        return;
    };
    // لا LF/CR عاريًا داخل الترويسات (تهريب طلبات).
    if head_text
        .replace("\r\n", "")
        .bytes()
        .any(|b| b == b'\n' || b == b'\r' || (b < b' ' && b != b'\t'))
    {
        write_response(&mut stream, &bad(400));
        return;
    }
    let mut lines = head_text.trim_end().split("\r\n");
    let Some(request_line) = lines.next() else {
        write_response(&mut stream, &bad(400));
        return;
    };
    let parts: Vec<&str> = request_line.split(' ').collect();
    if parts.len() != 3 || parts[2] != "HTTP/1.1" {
        write_response(&mut stream, &bad(400));
        return;
    }
    let (method, target) = (parts[0], parts[1]);
    let mut content_length: Option<usize> = None;
    let mut service: Option<ServiceId> = None;
    let mut host: Option<String> = None;
    for line in lines {
        // لا طيّ ترويسة (obs-fold) ولا اسم بمسافات.
        if line.starts_with([' ', '\t']) {
            write_response(&mut stream, &bad(400));
            return;
        }
        let Some((name, value)) = line.split_once(':') else {
            write_response(&mut stream, &bad(400));
            return;
        };
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            write_response(&mut stream, &bad(400));
            return;
        }
        let name = name.to_ascii_lowercase();
        let value = value.trim();
        match name.as_str() {
            "content-length" => {
                if content_length.is_some() {
                    write_response(&mut stream, &bad(400));
                    return;
                }
                match value.parse::<usize>() {
                    Ok(n) => content_length = Some(n),
                    Err(_) => {
                        write_response(&mut stream, &bad(400));
                        return;
                    }
                }
            }
            "x-onyx-service" => {
                if service.is_some() {
                    write_response(&mut stream, &bad(400));
                    return;
                }
                service = ServiceId::from_key(value);
                if service.is_none() {
                    write_response(&mut stream, &bad(400));
                    return;
                }
            }
            "host" => {
                if host.is_some() {
                    write_response(&mut stream, &bad(400));
                    return;
                }
                host = Some(value.to_ascii_lowercase());
            }
            "transfer-encoding" | "expect" => {
                write_response(&mut stream, &bad(400));
                return;
            }
            _ => {}
        }
    }
    let body_len = content_length.unwrap_or(0);
    if body_len > crate::MAX_BODY_BYTES {
        write_response(&mut stream, &bad(413));
        return;
    }
    let Some(service) = service else {
        write_response(&mut stream, &bad(400));
        return;
    };
    // Host يجب أن يكون سلطتنا المحلية نفسها: صفحة ويب
    // تعيد ربط DNS إلى 127.0.0.1 لا تصل المعالج.
    let local_port = stream.local_addr().map(|a| a.port()).unwrap_or(0);
    let host_ok = host.as_deref().is_some_and(|h| {
        h == format!("127.0.0.1:{local_port}")
            || h == format!("localhost:{local_port}")
            || h == format!("[::1]:{local_port}")
    });
    if !host_ok {
        write_response(&mut stream, &bad(400));
        return;
    }
    if validate_request(method, target.trim_start_matches('/'), body_len).is_err()
        || !target.starts_with('/')
    {
        write_response(&mut stream, &bad(400));
        return;
    }
    let mut body = vec![0u8; body_len];
    if stream.read_exact(&mut body).is_err() {
        write_response(&mut stream, &bad(400));
        return;
    }
    let local = stream
        .local_addr()
        .map(|a| a.to_string())
        .unwrap_or_else(|_| "127.0.0.1".into());
    let request = Request {
        service,
        // الطريقة تحققت من القائمة، فتُقابل بثابتها.
        method: match method {
            "GET" => "GET",
            "POST" => "POST",
            "PUT" => "PUT",
            "PATCH" => "PATCH",
            "DELETE" => "DELETE",
            _ => "HEAD",
        },
        url: format!("http://{local}{target}"),
        body,
    };
    let response = handler(&request);
    write_response(&mut stream, &response);
}

/// عميل نقل محلي فقط: يرفض غير loopback قبل أي مقبس.
#[derive(Debug, Clone)]
pub struct LoopbackTransport {
    pub timeout: Duration,
}

impl Default for LoopbackTransport {
    fn default() -> Self {
        Self {
            timeout: IO_TIMEOUT,
        }
    }
}

impl LoopbackTransport {
    /// تحليل URL طلبنا: `http://127.0.0.1:منفذ/مسار`
    /// (أو localhost/[::1]) فقط.
    fn parse_target(url: &str) -> Option<(SocketAddr, String, String)> {
        let rest = url.strip_prefix("http://")?;
        let (authority, path) = match rest.split_once('/') {
            Some((a, p)) => (a, format!("/{p}")),
            None => (rest, "/".to_string()),
        };
        let (host, port) = if let Some(after) = authority.strip_prefix('[') {
            let (inside, tail) = after.split_once(']')?;
            (inside.to_string(), tail.strip_prefix(':')?)
        } else {
            let (h, p) = authority.rsplit_once(':')?;
            (h.to_string(), p)
        };
        let port: u16 = port.parse().ok()?;
        if port == 0 {
            return None;
        }
        let ip: std::net::IpAddr = if host == "localhost" || host.ends_with(".localhost") {
            "127.0.0.1".parse().unwrap()
        } else {
            host.parse().ok()?
        };
        if !ip.is_loopback() {
            return None;
        }
        Some((SocketAddr::new(ip, port), authority.to_string(), path))
    }
}

impl Transport for LoopbackTransport {
    fn send(&mut self, request: &Request) -> Result<Response, TransportError> {
        let (addr, authority, path) =
            Self::parse_target(&request.url).ok_or(TransportError::InvalidRequest)?;
        validate_request(
            request.method,
            path.trim_start_matches('/'),
            request.body.len(),
        )?;
        let mut stream =
            TcpStream::connect_timeout(&addr, self.timeout).map_err(|_| TransportError::Failed)?;
        let _ = stream.set_read_timeout(Some(self.timeout));
        let _ = stream.set_write_timeout(Some(self.timeout));
        let head = format!(
            "{} {} HTTP/1.1\r\nhost: {}\r\nx-onyx-service: {}\r\ncontent-length: {}\r\ncontent-type: application/octet-stream\r\nconnection: close\r\n\r\n",
            request.method,
            path,
            authority,
            request.service.key(),
            request.body.len()
        );
        stream
            .write_all(head.as_bytes())
            .and_then(|_| stream.write_all(&request.body))
            .map_err(|_| TransportError::Failed)?;
        let head =
            read_until(&mut stream, b"\r\n\r\n", MAX_HEADER_BYTES).ok_or(TransportError::Failed)?;
        let head_text = std::str::from_utf8(&head).map_err(|_| TransportError::Failed)?;
        let mut lines = head_text.trim_end().split("\r\n");
        let status_line = lines.next().ok_or(TransportError::Failed)?;
        let mut status_parts = status_line.split(' ');
        if status_parts.next() != Some("HTTP/1.1") {
            return Err(TransportError::Failed);
        }
        let status: u16 = status_parts
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or(TransportError::Failed)?;
        let mut content_length: Option<usize> = None;
        for line in lines {
            if line.starts_with([' ', '\t']) {
                return Err(TransportError::Failed);
            }
            if let Some((name, value)) = line.split_once(':') {
                if name.trim().eq_ignore_ascii_case("content-length") {
                    if content_length.is_some() {
                        return Err(TransportError::Failed);
                    }
                    content_length = value.trim().parse().ok();
                }
                if name.trim().eq_ignore_ascii_case("transfer-encoding") {
                    return Err(TransportError::Failed);
                }
            } else {
                return Err(TransportError::Failed);
            }
        }
        let body_len = content_length.ok_or(TransportError::Failed)?;
        if body_len > crate::MAX_BODY_BYTES {
            return Err(TransportError::Failed);
        }
        let mut body = vec![0u8; body_len];
        stream
            .read_exact(&mut body)
            .map_err(|_| TransportError::Failed)?;
        Ok(Response { status, body })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Envelope;
    use crate::{Gate, Registry};
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn registry_to_loopback_server_end_to_end_with_protocol() {
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_in = Arc::clone(&hits);
        let key = b"loopback-channel-key";
        let server = LoopbackServer::spawn(move |request| {
            hits_in.fetch_add(1, Ordering::SeqCst);
            // الخادم يفك المغلف الموقّع ويرفض العبث بـ400.
            match Envelope::decode(key, &request.body, Some(request.service), 1100) {
                Ok(env) => Response {
                    status: 200,
                    body: env.payload,
                },
                Err(_) => Response {
                    status: 400,
                    body: Vec::new(),
                },
            }
        })
        .unwrap();
        assert!(server.addr().ip().is_loopback());

        let mut reg = Registry::new();
        // بلا موافقة: البوابة تمنع ولا يصل الخادم شيء.
        reg.configure(ServiceId::Sync, Some(&server.origin()), true, false)
            .unwrap();
        let mut transport = LoopbackTransport::default();
        assert_eq!(
            reg.call(&mut transport, ServiceId::Sync, "POST", "v1/commit", vec![]),
            Err(TransportError::Gated(Gate::NeedsConsent))
        );
        assert_eq!(hits.load(Ordering::SeqCst), 0);

        reg.configure(ServiceId::Sync, Some(&server.origin()), true, true)
            .unwrap();
        assert_eq!(reg.gate(ServiceId::Sync), Gate::ReadyLocal);
        let envelope = Envelope {
            service: ServiceId::Sync,
            kind: 1,
            request_id: [9u8; 16],
            issued_at: 1000,
            expires_at: 1300,
            payload: b"sealed-entity".to_vec(),
        }
        .encode(key)
        .unwrap();
        let response = reg
            .call(
                &mut transport,
                ServiceId::Sync,
                "POST",
                "v1/commit",
                envelope,
            )
            .unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(response.body, b"sealed-entity".to_vec());
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        server.shutdown();
    }

    #[test]
    fn transport_refuses_non_loopback_and_server_rejects_malformed() {
        let mut transport = LoopbackTransport::default();
        for url in [
            "http://192.168.1.1:9000/v1",
            "https://127.0.0.1:9000/v1",
            "http://example.com:9000/v1",
        ] {
            assert_eq!(
                transport.send(&Request {
                    service: ServiceId::Sync,
                    method: "POST",
                    url: url.into(),
                    body: vec![],
                }),
                Err(TransportError::InvalidRequest),
                "{url}"
            );
        }

        let hits = Arc::new(AtomicUsize::new(0));
        let hits_in = Arc::clone(&hits);
        let server = LoopbackServer::spawn(move |_| {
            hits_in.fetch_add(1, Ordering::SeqCst);
            Response {
                status: 200,
                body: Vec::new(),
            }
        })
        .unwrap();
        // طلب خام فاسد: 400 بلا معالج. وجسم فوق الحد: 413.
        let authority = server.addr().to_string();
        let oversize = format!(
            "POST /v1 HTTP/1.1\r\nhost: {authority}\r\nx-onyx-service: sync\r\ncontent-length: 99999999\r\n\r\n"
        );
        let no_service =
            format!("POST /v1 HTTP/1.1\r\nhost: {authority}\r\ncontent-length: 0\r\n\r\n");
        // إعادة ربط DNS: Host غريب ولو على مقبسنا المحلي.
        let rebound = "POST /v1 HTTP/1.1\r\nhost: evil.example.com\r\nx-onyx-service: sync\r\ncontent-length: 0\r\n\r\n".to_string();
        let dup_service = format!(
            "POST /v1 HTTP/1.1\r\nhost: {authority}\r\nx-onyx-service: sync\r\nx-onyx-service: talk\r\ncontent-length: 0\r\n\r\n"
        );
        for (raw, want) in [
            ("GARBAGE\r\n\r\n".to_string(), "400"),
            (oversize, "413"),
            (no_service, "400"),
            (rebound, "400"),
            (dup_service, "400"),
        ] {
            let mut stream = TcpStream::connect(server.addr()).unwrap();
            stream.write_all(raw.as_bytes()).unwrap();
            let raw = &raw;
            let mut buf = String::new();
            stream.read_to_string(&mut buf).unwrap();
            assert!(buf.contains(want), "{raw:?} -> {buf:?}");
        }
        assert_eq!(hits.load(Ordering::SeqCst), 0);
        server.shutdown();
    }
}
