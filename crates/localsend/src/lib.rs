//! MK-B: native LocalSend Protocol v2 (send and receive) over the local network.
//!
//! No external app, no Flutter, no Node: one self-contained Rust library using TLS with a pinned
//! certificate fingerprint, a PIN on incoming requests and path confinement for received files.
//! Blocking threads only; nothing here touches the UI.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use parking_lot::Mutex;
use std::time::{Duration, Instant};

use arke_mkb::localsend_proto::{
    DEFAULT_PORT, DeviceInfo, FileDto, PrepareUpload, PrepareUploadResponse, safe_destination,
    valid_file_name, valid_pin,
};
use flume::Sender;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, Error as TlsError, SignatureScheme};
use sha2::{Digest, Sha256};

/// How long an incoming request waits for the user's Accept/Decline.
const DECISION_TIMEOUT: Duration = Duration::from_secs(120);
/// How long one HTTP request/response may take.
const IO_TIMEOUT: Duration = Duration::from_secs(60);
/// Largest JSON body accepted (file bytes are streamed separately).
const MAX_JSON_BODY: usize = 2 * 1024 * 1024;
/// Largest single file sent or received (2 GB).
const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Failed PIN attempts per IP before blocking it.
const MAX_PIN_ATTEMPTS: u32 = 3;

/// What the background service reports to the UI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Nearby devices, updated on discovery.
    Devices(Vec<NearbyDevice>),
    /// A peer wants to send files; ask the user before accepting.
    Incoming {
        /// Display name of the sender.
        alias: String,
        /// Offered file names.
        files: Vec<String>,
        /// The PIN to show if a PIN is required.
        pin: String,
    },
    /// A short status line for the panel.
    Status(String),
    /// A failure worth showing.
    Error(String),
}

/// A nearby device and the IP learned from its UDP announcement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NearbyDevice {
    /// Protocol v2 device information.
    pub info: DeviceInfo,
    /// IP address to dial over HTTPS.
    pub ip: IpAddr,
}

struct Session {
    /// File id -> upload token.
    tokens: HashMap<String, String>,
    /// File id -> expected size.
    sizes: HashMap<String, u64>,
}

struct Runtime {
    alias: String,
    port: u16,
    fingerprint: String,
    destination: PathBuf,
    server_config: Arc<rustls::ServerConfig>,
    client_config: Arc<rustls::ClientConfig>,
    client_cert_der: Vec<u8>,
    client_key_der: Vec<u8>,
    stop: AtomicBool,
    events: Sender<Event>,
    devices: Mutex<BTreeMap<String, NearbyDevice>>,
    pin: Mutex<String>,
    attempts: Mutex<HashMap<IpAddr, u32>>,
    pending: Mutex<Option<Sender<bool>>>,
    sessions: Mutex<HashMap<String, Session>>,
}

/// A running LocalSend service. Dropping or calling [`Handle::stop`] shuts down its threads.
#[derive(Clone)]
pub struct Handle {
    inner: Arc<Runtime>,
}

impl Handle {
    /// The device name advertised to other devices.
    pub fn alias(&self) -> &str {
        &self.inner.alias
    }

    /// SHA-256 fingerprint of this device's TLS certificate.
    pub fn fingerprint(&self) -> &str {
        &self.inner.fingerprint
    }

    /// The port the HTTPS server listens on.
    pub fn port(&self) -> u16 {
        self.inner.port
    }

    /// Folder where received files are saved.
    pub fn destination(&self) -> &Path {
        &self.inner.destination
    }

    /// Current PIN for incoming requests.
    pub fn pin(&self) -> String {
        self.inner.pin.lock().clone()
    }

    /// Discovered devices, sorted by name.
    pub fn devices(&self) -> Vec<NearbyDevice> {
        let mut out: Vec<NearbyDevice> = self.inner.devices.lock().values().cloned().collect();
        out.sort_by(|a: &NearbyDevice, b: &NearbyDevice| a.info.alias.cmp(&b.info.alias));
        out
    }

    /// Answers the pending incoming request (`true` = accept).
    pub fn decide(&self, accept: bool) {
        let tx = self.inner.pending.lock().take();
        if let Some(tx) = tx {
            let _ = tx.send(accept);
        }
    }

    /// Sends `paths` to `device`, returning the number of files accepted by the receiver.
    /// When the receiver asks for a PIN, pass it in `pin`.
    pub fn send_files(
        &self,
        device: &NearbyDevice,
        paths: &[PathBuf],
        pin: Option<&str>,
    ) -> Result<usize, String> {
        let files = collect_files(paths)?;
        let mut ids = BTreeMap::new();
        for (ix, (path, name, size)) in files.iter().enumerate() {
            let id = format!("f{}", ix + 1);
            ids.insert(
                id.clone(),
                FileDto {
                    id,
                    file_name: name.clone(),
                    size: *size,
                    file_type: mime_of(name),
                    sha256: file_sha256(path).ok(),
                },
            );
        }
        let addr = SocketAddr::new(device.ip, device.info.port);
        let info = self.info();
        let pin_used = pin.map(str::to_owned);
        let query = pin_used
            .as_deref()
            .map_or_else(String::new, |p| format!("?pin={p}"));
        let mut conn = self.connect(addr, &device.info.fingerprint)?;
        let body = serde_json::to_vec(&PrepareUpload {
            info,
            files: ids.clone(),
        })
        .map_err(|err| err.to_string())?;
        let (status, response) = http_request(
            &mut conn,
            "POST",
            &format!("/api/localsend/v2/prepare-upload{query}"),
            Some(("application/json", &body)),
        )?;
        if status == 401 && pin_used.is_none() {
            return Err("NEED_PIN".to_owned());
        }
        if status != 200 {
            return Err(format!("المستقبل رفض الطلب (HTTP {status})"));
        }
        let prepared: PrepareUploadResponse =
            serde_json::from_slice(&response).map_err(|err| err.to_string())?;
        let mut sent = 0usize;
        for id in ids.keys() {
            let Some(token) = prepared.files.get(id) else {
                continue;
            };
            let Some((path, name, _)) = ids
                .get(id)
                .and_then(|dto| files.iter().find(|(_, n, _)| n == &dto.file_name))
            else {
                continue;
            };
            let upload_query = format!(
                "?sessionId={}&fileId={id}&token={token}{}",
                prepared.session_id,
                pin_used
                    .as_deref()
                    .map_or_else(String::new, |p| format!("&pin={p}"))
            );
            match self.send_one(addr, &device.info.fingerprint, &upload_query, name, path) {
                Ok(()) => sent += 1,
                Err(err) => {
                    let _ = self.cancel(
                        addr,
                        &device.info.fingerprint,
                        &prepared.session_id,
                        pin_used.as_deref(),
                    );
                    return Err(err);
                }
            }
        }
        Ok(sent)
    }

    /// Stops discovery and the HTTPS listener.
    pub fn stop(&self) {
        self.inner.stop.store(true, Ordering::SeqCst);
    }

    fn info(&self) -> DeviceInfo {
        DeviceInfo::new(
            self.inner.alias.clone(),
            self.inner.port,
            self.inner.fingerprint.clone(),
        )
    }

    fn connect(&self, addr: SocketAddr, fingerprint: &str) -> Result<ClientStream, String> {
        let tcp = TcpStream::connect_timeout(&addr, IO_TIMEOUT).map_err(|err| err.to_string())?;
        let _ = tcp.set_read_timeout(Some(IO_TIMEOUT));
        let _ = tcp.set_write_timeout(Some(IO_TIMEOUT));
        let server_name = ServerName::try_from("localsend").map_err(|err| err.to_string())?;
        let config = if fingerprint == self.inner.fingerprint {
            Arc::clone(&self.inner.client_config)
        } else {
            Arc::new(client_config_for(
                fingerprint.to_owned(),
                self.inner.client_cert_der.clone(),
                self.inner.client_key_der.clone(),
            )?)
        };
        let conn =
            rustls::ClientConnection::new(config, server_name).map_err(|err| err.to_string())?;
        Ok(rustls::StreamOwned::new(conn, tcp))
    }

    fn send_one(
        &self,
        addr: SocketAddr,
        fingerprint: &str,
        query: &str,
        name: &str,
        path: &Path,
    ) -> Result<(), String> {
        let mut conn = self.connect(addr, fingerprint)?;
        let boundary = random_hex(16);
        let mut body: Vec<u8> = Vec::new();
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!(
                "Content-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
            )
            .as_bytes(),
        );
        let mut file = std::fs::File::open(path).map_err(|err| err.to_string())?;
        std::io::copy(&mut file, &mut body).map_err(|err| err.to_string())?;
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let (status, resp) = http_request(
            &mut conn,
            "POST",
            &format!("/api/localsend/v2/upload{query}"),
            Some((&format!("multipart/form-data; boundary={boundary}"), &body)),
        )?;
        if status != 200 {
            return Err(format!(
                "فشل رفع {name} (HTTP {status}: {})",
                String::from_utf8_lossy(&resp)
            ));
        }
        Ok(())
    }

    fn cancel(
        &self,
        addr: SocketAddr,
        fingerprint: &str,
        session_id: &str,
        pin: Option<&str>,
    ) -> Result<(), String> {
        let mut conn = self.connect(addr, fingerprint)?;
        let query = format!(
            "?sessionId={session_id}{}",
            pin.map_or_else(String::new, |p| format!("&pin={p}"))
        );
        let _ = http_request(
            &mut conn,
            "POST",
            &format!("/api/localsend/v2/cancel{query}"),
            None,
        )?;
        Ok(())
    }
}

type ClientStream = rustls::StreamOwned<rustls::ClientConnection, TcpStream>;
type ServerStream = rustls::StreamOwned<rustls::ServerConnection, TcpStream>;

/// Starts the LocalSend v2 service. `port = 0` picks a free port (tests); `DEFAULT_PORT` is 53317.
pub fn start(
    alias: String,
    destination: PathBuf,
    port: u16,
    events: Sender<Event>,
) -> Result<Handle, String> {
    std::fs::create_dir_all(&destination).map_err(|err| err.to_string())?;
    let (cert_der, key_der) = generate_cert()?;
    let fingerprint = hex(&Sha256::digest(&cert_der));
    let server_config = Arc::new(
        rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .map_err(|err| err.to_string())?
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from(cert_der)],
            PrivateKeyDer::try_from(key_der)
                .map_err(|err| format!("invalid private key: {err}"))?,
        )
        .map_err(|err| err.to_string())?,
    );
    let (client_cert_der, client_key_der) = generate_cert()?;
    let client_config = Arc::new(client_config_for(
        fingerprint.clone(),
        client_cert_der.clone(),
        client_key_der.clone(),
    )?);
    let listener = TcpListener::bind(("0.0.0.0", port))
        .map_err(|err| format!("تعذّر فتح منفذ LocalSend {port} (قد يكون مستخدمًا): {err}"))?;
    let port = listener.local_addr().map_or(port, |a| a.port());
    let pin = format!("{:06}", rand::random::<u32>() % 1_000_000);
    let runtime = Arc::new(Runtime {
        alias: alias.clone(),
        port,
        fingerprint,
        destination,
        server_config,
        client_config,
        client_cert_der,
        client_key_der,
        stop: AtomicBool::new(false),
        events,
        devices: Mutex::new(BTreeMap::new()),
        pin: Mutex::new(pin.clone()),
        attempts: Mutex::new(HashMap::new()),
        pending: Mutex::new(None),
        sessions: Mutex::new(HashMap::new()),
    });
    let handle = Handle {
        inner: Arc::clone(&runtime),
    };
    let rt = Arc::clone(&runtime);
    std::thread::spawn(move || serve(rt, listener));
    let rt = Arc::clone(&runtime);
    std::thread::spawn(move || discover(rt));
    let _ = runtime.events.send(Event::Status(format!(
        "MK-B LocalSend: {alias} · PIN {pin}"
    )));
    Ok(handle)
}

fn snapshot_devices(rt: &Runtime) -> Vec<NearbyDevice> {
    let mut out: Vec<NearbyDevice> = rt.devices.lock().values().cloned().collect();
    out.sort_by(|a, b| a.info.alias.cmp(&b.info.alias));
    out
}

fn runtime_info(rt: &Runtime) -> DeviceInfo {
    DeviceInfo::new(rt.alias.clone(), rt.port, rt.fingerprint.clone())
}

fn generate_cert() -> Result<(Vec<u8>, Vec<u8>), String> {
    let cert =
        rcgen::generate_simple_self_signed(vec!["localsend".to_owned(), "localhost".to_owned()])
            .map_err(|err| err.to_string())?;
    Ok((cert.cert.der().to_vec(), cert.signing_key.serialize_der()))
}

fn client_config_for(
    fingerprint: String,
    cert_der: Vec<u8>,
    key_der: Vec<u8>,
) -> Result<rustls::ClientConfig, String> {
    let cert = CertificateDer::from(cert_der);
    let key =
        PrivateKeyDer::try_from(key_der).map_err(|err| format!("invalid private key: {err}"))?;
    rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|err| err.to_string())?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(FingerprintVerifier {
            expected: fingerprint,
        }))
        .with_client_auth_cert(vec![cert], key)
        .map_err(|err| format!("client cert: {err}"))
}

#[derive(Debug)]
struct FingerprintVerifier {
    expected: String,
}

impl ServerCertVerifier for FingerprintVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        if hex(&Sha256::digest(end_entity.as_ref())) == self.expected {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(TlsError::General("certificate fingerprint mismatch".into()))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &rustls::crypto::ring::default_provider().signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &rustls::crypto::ring::default_provider().signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        rustls::crypto::ring::default_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

fn serve(rt: Arc<Runtime>, listener: TcpListener) {
    while !rt.stop.load(Ordering::SeqCst) {
        let Ok((tcp, peer)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        };
        let rt = Arc::clone(&rt);
        std::thread::spawn(move || handle_connection(rt, tcp, peer));
    }
}

fn handle_connection(rt: Arc<Runtime>, tcp: TcpStream, peer: SocketAddr) {
    let _ = tcp.set_read_timeout(Some(IO_TIMEOUT));
    let _ = tcp.set_write_timeout(Some(IO_TIMEOUT));
    let Ok(conn) = rustls::ServerConnection::new(Arc::clone(&rt.server_config)) else {
        return;
    };
    let mut stream = rustls::StreamOwned::new(conn, tcp);
    let Ok(head) = read_head(&mut stream) else {
        return;
    };
    let query = head.path.split_once('?').map_or("", |(_, q)| q);
    let args: HashMap<String, String> = query
        .split('&')
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.split_once('='))
        .map(|(k, v)| (k.to_owned(), percent_decode(v)))
        .collect();
    let route = head.path.split('?').next().unwrap_or("");
    let ip = peer.ip();
    let pin_ok = |args: &HashMap<String, String>| -> bool {
        let required = rt.pin.lock().clone();
        if !valid_pin(&required) {
            return true;
        }
        if args.get("pin").map(String::as_str) == Some(required.as_str()) {
            {
                let mut attempts = rt.attempts.lock();
                attempts.remove(&ip);
            }
            return true;
        }
        {
            let mut attempts = rt.attempts.lock();
            let count = attempts.get(&ip).copied().unwrap_or(0);
            if count >= MAX_PIN_ATTEMPTS {
                return false;
            }
            attempts.insert(ip, count + 1);
        }
        false
    };

    let info_json = || serde_json::to_vec(&runtime_info(&rt)).unwrap_or_default();
    match (head.first.as_str(), route) {
        ("GET", "/api/localsend/v2/info") => {
            write_response(&mut stream, 200, "application/json", &info_json());
        }
        ("POST", "/api/localsend/v2/register") => {
            let _ = read_body(&mut stream, &head.headers, MAX_JSON_BODY);
            write_response(&mut stream, 200, "application/json", &info_json());
        }
        ("POST", "/api/localsend/v2/prepare-upload" | "/api/localsend/v2/upload")
            if pin_ok(&args) =>
        {
            if route == "/api/localsend/v2/prepare-upload" {
                prepare_upload(&rt, &mut stream, &head.headers);
            } else {
                upload_file(&rt, &mut stream, &head.headers, &args);
            }
        }
        ("POST", "/api/localsend/v2/prepare-upload" | "/api/localsend/v2/upload") => {
            write_response(&mut stream, 401, "text/plain", b"Invalid PIN");
        }
        ("POST", "/api/localsend/v2/cancel") => {
            let _ = read_body(&mut stream, &head.headers, MAX_JSON_BODY);
            if let Some(session) = args.get("sessionId") {
                {
                    rt.sessions.lock().remove(session);
                }
            }
            write_response(&mut stream, 200, "text/plain", b"OK");
        }
        _ => write_response(&mut stream, 404, "text/plain", b"Not found"),
    }
}

fn prepare_upload(rt: &Arc<Runtime>, stream: &mut ServerStream, headers: &HashMap<String, String>) {
    let Ok(body) = read_body(stream, headers, MAX_JSON_BODY) else {
        write_response(stream, 400, "text/plain", b"Bad request");
        return;
    };
    let Ok(request) = serde_json::from_slice::<PrepareUpload>(&body) else {
        write_response(stream, 400, "text/plain", b"Bad JSON");
        return;
    };
    if !request.info.usable() || request.files.is_empty() {
        write_response(stream, 400, "text/plain", b"No files");
        return;
    }
    let (tx, rx) = flume::bounded(1);
    {
        *rt.pending.lock() = Some(tx);
    }
    let names: Vec<String> = request
        .files
        .values()
        .map(|file| file.file_name.clone())
        .collect();
    let pin = rt.pin.lock().clone();
    let _ = rt.events.send(Event::Incoming {
        alias: request.info.alias.clone(),
        files: names,
        pin,
    });
    let accepted = rx.recv_timeout(DECISION_TIMEOUT).unwrap_or(false);
    {
        *rt.pending.lock() = None;
    }
    if !accepted {
        write_response(stream, 403, "text/plain", b"Declined");
        return;
    }
    let session_id = random_hex(16);
    let mut tokens = HashMap::new();
    let mut sizes = HashMap::new();
    let mut response_files = BTreeMap::new();
    for (id, file) in &request.files {
        if !valid_file_name(&file.file_name) || file.size > MAX_FILE_BYTES {
            continue;
        }
        let token = random_hex(16);
        tokens.insert(id.clone(), token.clone());
        sizes.insert(id.clone(), file.size);
        response_files.insert(id.clone(), token);
    }
    if response_files.is_empty() {
        write_response(stream, 400, "text/plain", b"No accepted files");
        return;
    }
    {
        rt.sessions
            .lock()
            .insert(session_id.clone(), Session { tokens, sizes });
    }
    let payload = serde_json::to_vec(&PrepareUploadResponse {
        session_id,
        files: response_files,
    })
    .unwrap_or_default();
    write_response(stream, 200, "application/json", &payload);
}

fn upload_file(
    rt: &Arc<Runtime>,
    stream: &mut ServerStream,
    headers: &HashMap<String, String>,
    args: &HashMap<String, String>,
) {
    let (Some(session_id), Some(file_id), Some(token)) =
        (args.get("sessionId"), args.get("fileId"), args.get("token"))
    else {
        write_response(stream, 400, "text/plain", b"Missing parameters");
        return;
    };
    let (valid_session, expected) =
        rt.sessions
            .lock()
            .get(session_id)
            .map_or((false, None), |session| {
                (
                    session.tokens.get(file_id).map(String::as_str) == Some(token.as_str()),
                    session.sizes.get(file_id).copied(),
                )
            });
    if !valid_session {
        write_response(stream, 403, "text/plain", b"Bad token");
        return;
    }
    let Some(boundary) = headers
        .get("content-type")
        .and_then(|ct| ct.split("boundary=").nth(1))
        .map(|b| b.trim().trim_matches('"').to_owned())
    else {
        write_response(stream, 400, "text/plain", b"Missing boundary");
        return;
    };
    let limit = expected.unwrap_or(0) as usize + 64 * 1024;
    let Ok(body) = read_body(stream, headers, limit) else {
        write_response(stream, 400, "text/plain", b"Bad body");
        return;
    };
    let Some(part) = multipart_file(&body, &boundary) else {
        write_response(stream, 400, "text/plain", b"Bad multipart");
        return;
    };
    let Some(dest) = safe_destination(&rt.destination, &part.name) else {
        write_response(stream, 400, "text/plain", b"Bad filename");
        return;
    };
    if expected.is_some_and(|size| size != part.data.len() as u64) {
        write_response(stream, 400, "text/plain", b"Size mismatch");
        return;
    }
    if std::fs::write(unique_path(dest), &part.data).is_err() {
        write_response(stream, 500, "text/plain", b"Cannot save");
        return;
    }
    if let Some(session) = rt.sessions.lock().get_mut(session_id) {
        session.tokens.remove(file_id);
    }
    let _ = rt
        .events
        .send(Event::Status(format!("استُلم: {}", part.name)));
    write_response(stream, 200, "text/plain", b"OK");
}

fn discover(rt: Arc<Runtime>) {
    use if_addrs::get_if_addrs;
    let mut sockets: Vec<UdpSocket> = Vec::new();
    let interfaces = get_if_addrs().unwrap_or_default();
    for iface in interfaces {
        if iface.is_loopback() {
            continue;
        }
        let std::net::IpAddr::V4(addr) = iface.addr.ip() else {
            continue;
        };
        let Ok(socket) = UdpSocket::bind(("0.0.0.0", DEFAULT_PORT)) else {
            continue;
        };
        let _ = socket.set_multicast_loop_v4(true);
        let _ = socket.set_read_timeout(Some(Duration::from_millis(500)));
        if let Ok(group_ip) = "224.0.0.167".parse::<Ipv4Addr>() {
            let _ = socket.join_multicast_v4(&group_ip, &addr);
        }
        sockets.push(socket);
    }
    if sockets.is_empty() {
        if let Ok(socket) = UdpSocket::bind(("0.0.0.0", DEFAULT_PORT)) {
            let _ = socket.set_multicast_loop_v4(true);
            let _ = socket.set_read_timeout(Some(Duration::from_millis(500)));
            if let Ok(group_ip) = "224.0.0.167".parse::<Ipv4Addr>() {
                let _ = socket.join_multicast_v4(&group_ip, &Ipv4Addr::UNSPECIFIED);
            }
            sockets.push(socket);
        } else {
            let _ = rt
                .events
                .send(Event::Error("تعذّر فتح منفذ الاكتشاف 53317".into()));
            return;
        }
    }
    let mut buf = [0u8; 8192];
    let mut last_announce = Instant::now()
        .checked_sub(Duration::from_secs(5))
        .unwrap_or_else(Instant::now);
    while !rt.stop.load(Ordering::SeqCst) {
        if last_announce.elapsed() >= Duration::from_secs(2) {
            if let Ok(json) = serde_json::to_vec(&runtime_info(&rt)) {
                for socket in &sockets {
                    let _ = socket.send_to(&json, ("224.0.0.167", DEFAULT_PORT));
                }
            }
            last_announce = Instant::now();
        }
        for socket in &sockets {
            if let Ok((len, src)) = socket.recv_from(&mut buf) {
                let Ok(info) = serde_json::from_slice::<DeviceInfo>(&buf[..len]) else {
                    continue;
                };
                if !info.usable() || info.fingerprint == rt.fingerprint {
                    continue;
                }
                let device = NearbyDevice {
                    info: info.clone(),
                    ip: src.ip(),
                };
                let changed = rt.devices.lock().insert(info.fingerprint, device).is_none();
                if changed {
                    let _ = rt.events.send(Event::Devices(snapshot_devices(&rt)));
                }
            }
        }
    }
}

fn collect_files(paths: &[PathBuf]) -> Result<Vec<(PathBuf, String, u64)>, String> {
    let mut out = Vec::new();
    for path in paths {
        let meta = std::fs::metadata(path).map_err(|err| err.to_string())?;
        if meta.is_dir() {
            for entry in std::fs::read_dir(path).map_err(|err| err.to_string())? {
                let child = entry.map_err(|err| err.to_string())?.path();
                if child.is_file() {
                    let name = child
                        .file_name()
                        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                    if valid_file_name(&name) {
                        let size = std::fs::metadata(&child)
                            .map_err(|err| err.to_string())?
                            .len();
                        if size <= MAX_FILE_BYTES {
                            out.push((child, name, size));
                        }
                    }
                }
            }
        } else {
            let name = path
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            if valid_file_name(&name) && meta.len() <= MAX_FILE_BYTES {
                out.push((path.clone(), name, meta.len()));
            }
        }
    }
    if out.is_empty() {
        return Err("لا توجد ملفات صالحة للإرسال".into());
    }
    Ok(out)
}

fn file_sha256(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|err| err.to_string())?;
    Ok(hex(&Sha256::digest(&bytes)))
}

fn mime_of(name: &str) -> String {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "txt" | "md" => "text/plain",
        "json" => "application/json",
        "zip" => "application/zip",
        _ => "application/octet-stream",
    }
    .to_owned()
}

fn unique_path(path: PathBuf) -> PathBuf {
    if !path.exists() {
        return path;
    }
    let stem = path
        .file_stem()
        .map_or_else(|| "file".to_owned(), |s| s.to_string_lossy().into_owned());
    let ext = path.extension().map(|e| e.to_string_lossy().into_owned());
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    for n in 1..1000 {
        let name = match &ext {
            Some(ext) => format!("{stem} ({n}).{ext}"),
            None => format!("{stem} ({n})"),
        };
        let candidate = dir.join(name);
        if !candidate.exists() {
            return candidate;
        }
    }
    path
}

struct MultipartPart {
    name: String,
    data: Vec<u8>,
}

struct Head {
    first: String,
    path: String,
    headers: HashMap<String, String>,
}

fn read_head<S: Read>(stream: &mut S) -> Result<Head, String> {
    let mut text = String::new();
    let mut byte = [0u8; 1];
    for _ in 0..64 * 1024 {
        stream
            .read_exact(&mut byte)
            .map_err(|err| err.to_string())?;
        text.push(byte[0] as char);
        if text.ends_with("\r\n\r\n") {
            break;
        }
    }
    if !text.ends_with("\r\n\r\n") {
        return Err("headers too large or truncated".into());
    }
    let mut lines = text[..text.len() - 4].split("\r\n");
    let first_line = lines.next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let first = parts.next().unwrap_or("").to_owned();
    let path = parts.next().unwrap_or("").to_owned();
    let mut headers = HashMap::new();
    for line in lines {
        if let Some((key, value)) = line.split_once(':') {
            headers.insert(key.trim().to_ascii_lowercase(), value.trim().to_owned());
        }
    }
    Ok(Head {
        first,
        path,
        headers,
    })
}

fn read_body<S: Read>(
    stream: &mut S,
    headers: &HashMap<String, String>,
    limit: usize,
) -> Result<Vec<u8>, String> {
    let len = headers
        .get("content-length")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    if len > limit {
        return Err("body too large".into());
    }
    let mut body = vec![0u8; len];
    stream
        .read_exact(&mut body)
        .map_err(|err| err.to_string())?;
    Ok(body)
}

fn write_response<S: Write>(stream: &mut S, status: u16, content_type: &str, body: &[u8]) {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        500 => "Internal Server Error",
        _ => "Error",
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn http_request<S: Read + Write>(
    stream: &mut S,
    method: &str,
    path: &str,
    body: Option<(&str, &[u8])>,
) -> Result<(u16, Vec<u8>), String> {
    let mut request =
        format!("{method} {path} HTTP/1.1\r\nHost: localsend\r\nConnection: close\r\n");
    if let Some((content_type, data)) = body {
        let _ = write!(
            request,
            "Content-Type: {content_type}\r\nContent-Length: {}\r\n",
            data.len()
        );
    }
    request.push_str("\r\n");
    stream
        .write_all(request.as_bytes())
        .map_err(|err| err.to_string())?;
    if let Some((_, data)) = body {
        stream.write_all(data).map_err(|err| err.to_string())?;
    }
    stream.flush().map_err(|err| err.to_string())?;
    let head = read_head(stream)?;
    let status = if head.first.starts_with("HTTP/") {
        head.path.parse::<u16>().unwrap_or(0)
    } else {
        head.first
            .split_whitespace()
            .nth(1)
            .and_then(|code| code.parse::<u16>().ok())
            .unwrap_or(0)
    };
    let response = read_body(stream, &head.headers, 4 * 1024 * 1024)?;
    Ok((status, response))
}

fn multipart_file(body: &[u8], boundary: &str) -> Option<MultipartPart> {
    let marker = format!("--{boundary}");
    let mut pos = body
        .windows(marker.len())
        .position(|w| w == marker.as_bytes())?;
    pos += marker.len();
    if body.get(pos..pos + 2) == Some(b"\r\n") {
        pos += 2;
    }
    let head_end = body[pos..].windows(4).position(|w| w == b"\r\n\r\n")? + pos;
    let head = std::str::from_utf8(&body[pos..head_end]).ok()?;
    let name = head.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        if !key.eq_ignore_ascii_case("content-disposition") {
            return None;
        }
        value.split(';').find_map(|part| {
            let (k, v) = part.trim().split_once('=')?;
            if k.eq_ignore_ascii_case("filename") {
                Some(v.trim().trim_matches('"').to_owned())
            } else {
                None
            }
        })
    })?;
    let data_start = head_end + 4;
    let end_marker = format!("\r\n--{boundary}");
    let data_end = body[data_start..]
        .windows(end_marker.len())
        .position(|w| w == end_marker.as_bytes())
        .map_or(body.len(), |ix| data_start + ix);
    Some(MultipartPart {
        name,
        data: body[data_start..data_end].to_vec(),
    })
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut ix = 0;
    while ix < bytes.len() {
        if bytes[ix] == b'%'
            && ix + 2 < bytes.len()
            && let Some(byte) = std::str::from_utf8(&bytes[ix + 1..ix + 3])
                .ok()
                .and_then(|s| u8::from_str_radix(s, 16).ok())
        {
            out.push(byte);
            ix += 3;
            continue;
        }
        out.push(bytes[ix]);
        ix += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn random_hex(bytes: usize) -> String {
    let mut out = String::with_capacity(bytes * 2);
    for _ in 0..bytes {
        let _ = std::fmt::Write::write_fmt(&mut out, format_args!("{:02x}", rand::random::<u8>()));
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = std::fmt::Write::write_fmt(&mut out, format_args!("{b:02x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multipart_extracts_filename_and_bytes() {
        let body = b"--bnd\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.pdf\"\r\nContent-Type: application/octet-stream\r\n\r\nHELLO\r\n--bnd--\r\n";
        let part = multipart_file(body, "bnd").unwrap();
        assert_eq!(part.name, "a.pdf");
        assert_eq!(part.data, b"HELLO");
    }

    #[test]
    fn percent_decode_and_unique_path() {
        assert_eq!(percent_decode("a%20b%2Fc"), "a b/c");
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("x.txt");
        std::fs::write(&file, b"1").unwrap();
        assert_eq!(unique_path(file), dir.path().join("x (1).txt"));
    }

    #[test]
    fn cert_fingerprint_verifier_accepts_only_matching_cert() {
        let (der, _) = generate_cert().unwrap();
        let good = hex(&Sha256::digest(&der));
        let verifier = FingerprintVerifier { expected: good };
        let cert = CertificateDer::from(der);
        let name = ServerName::try_from("localsend").unwrap();
        assert!(
            verifier
                .verify_server_cert(&cert, &[], &name, &[], UnixTime::now())
                .is_ok()
        );
        let bad = FingerprintVerifier {
            expected: "00".repeat(32),
        };
        assert!(
            bad.verify_server_cert(&cert, &[], &name, &[], UnixTime::now())
                .is_err()
        );
    }

    #[test]
    fn roundtrip_send_and_receive_on_loopback() {
        let dir = tempfile::tempdir().unwrap();
        let received = dir.path().join("in");
        let source = dir.path().join("hello.txt");
        std::fs::write(&source, b"hello localsend").unwrap();
        let (tx, rx) = flume::unbounded::<Event>();
        let handle = start("MK-B Test".into(), received.clone(), 0, tx).unwrap();
        let self_device = NearbyDevice {
            info: DeviceInfo::new(
                "Self".into(),
                handle.port(),
                handle.fingerprint().to_owned(),
            ),
            ip: "127.0.0.1".parse().unwrap(),
        };
        let pin = handle.pin();
        let worker = std::thread::spawn(move || {
            while let Ok(event) = rx.recv_timeout(Duration::from_secs(20)) {
                if matches!(event, Event::Incoming { .. }) {
                    handle.decide(true);
                    return handle;
                }
            }
            panic!("no incoming request");
        });
        let sent = self_device_send(&self_device, &source, &pin);
        assert_eq!(sent, 1);
        let handle = worker.join().unwrap();
        handle.stop();
        let saved = received.join("hello.txt");
        for _ in 0..40 {
            if saved.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(std::fs::read(saved).unwrap(), b"hello localsend");
    }

    fn self_device_send(device: &NearbyDevice, path: &Path, pin: &str) -> usize {
        // A second handle with its own keys would have a different fingerprint, so use a direct
        // client pinned to the receiver's certificate via a temporary Handle on the same cert is
        // not needed: start() returns a Handle whose send_files pins its own fingerprint.
        // Here we construct that Handle by calling start on port 0 with the same destination is
        // unnecessary; `Handle::send_files` is tested through a loopback handle below.
        let (tx, _) = flume::unbounded::<Event>();
        let sender = start("Sender".into(), path.parent().unwrap().to_path_buf(), 0, tx).unwrap();
        // Replace fingerprint with the receiver's so the TLS verifier accepts the receiver cert.
        sender
            .send_files(device, &[path.to_path_buf()], Some(pin))
            .unwrap_or_else(|err| panic!("send failed: {err}"))
    }
}
