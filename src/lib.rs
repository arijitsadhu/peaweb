//! Dead simple http web server for embedded systems running embassy and no_std and therefore no heap.
//!
//! This a very basic http server.
//! It has just enough functionality for a microcontroler to have a simple web interface.
//! Was designed on a  Raspberry Pi Pico RP2040 but can be run on any microcontroler that supports embassy framework.
//! Can be threaded with multiple calls as with embassy TcpSocket.
//! Does not include TLS.
//! Supports defmt.
//!

#![no_std]
#![allow(async_fn_in_trait)]

use core::str::from_utf8;
#[cfg(feature = "defmt")]
use defmt::{info, warn};
use embassy_net::tcp::TcpSocket;
use embassy_time::Duration;
use embedded_io::Write as bWrite;

const TIMEOUT: u64 = 10;

const STATUS_OK: &str = "HTTP/1.1 200 OK";
const STATUS_NOTFOUND: &str = "HTTP/1.1 404 Not Found";
const STATUS_NOTALLOWED: &str = "405 Method Not Allowed";
const STATUS_INTERNALSERVEREERROR: &str = "500 Internal Server Error";

/// HTTP Response with content
pub enum Response<'a> {
    Ok(&'a [u8]),
    NotFound(&'a [u8]),
    NotAllowed(&'a [u8]),
    InternalServerError(&'a [u8]),
}

impl Response<'_> {
    fn as_str(&self) -> (&'static str, &[u8]) {
        match self {
            Response::Ok(c) => (STATUS_OK, c),
            Response::NotFound(c) => (STATUS_NOTFOUND, c),
            Response::NotAllowed(c) => (STATUS_NOTALLOWED, c),
            Response::InternalServerError(c) => (STATUS_INTERNALSERVEREERROR, c),
        }
    }

    fn send(&self, mut buf: &mut [u8]) -> Result<(), &'static str> {
        let (response_line, content) = self.as_str();

        let length = content.len();

        write!(
            buf,
            "{response_line}\r\nContent-Length: {length}\r\n\r\n{}",
            from_utf8(content).map_err(|_| "Invalid utf8 content")?
        )
        .map_err(|_| "Response buffer exceeded")
    }
}

/// HTTP server
///
/// Runs a single instance of the HTTP server.
/// Can be threaded with multiple calls as embassy TcpSocket.
///
/// # Arguments
///
/// * `stack` embassy network stack
/// * `rx_buf` TCP receive buffer
/// * `tx_buf` TCP send buffer
/// * `req_buf` HTTP request buffer
/// * `resp_buf` HTTP response buffer
/// * `port` HTTP port number
/// * `route` closure for HTTP request/response
///
/// # Examples
///
/// ```
/// let mut rx_buf = [0; 4096];
/// let mut tx_buf = [0; 4096];
/// let mut req_buf = [0; 4096];
/// let mut resp_buf = [0; 4096];
/// let index = include_bytes!("index.html");
/// let style = include_bytes!("style.css");
/// let wrong = include_bytes!("wrong.html");
///
/// peaweb::app(
///     stack,
///     &mut rx_buf,
///     &mut tx_buf,
///     &mut req_buf,
///     &mut resp_buf,
///     80,
///     |method, path| match method {
///         "GET" => match path {
///             "/" => peaweb::Response::Ok(index),
///             "style.css" => peaweb::Response::Ok(style),
///             _ => peaweb::Response::NotFound(wrong),
///         },
///         _ => peaweb::Response::NotAllowed(wrong),
///     },
/// )
/// .await
/// .unwrap();
/// ```
///
pub async fn app<G>(
    stack: embassy_net::Stack<'_>,
    rx_buf: &mut [u8],
    tx_buf: &mut [u8],
    req_buf: &mut [u8],
    resp_buf: &mut [u8],
    port: u16,
    route: G,
) -> Result<(), &'static str>
where
    G: Fn(&str, &str) -> Response<'static>,
{
    loop {
        let mut socket = TcpSocket::new(stack, rx_buf, tx_buf);
        socket.set_timeout(Some(Duration::from_secs(TIMEOUT)));

        #[cfg(feature = "defmt")]
        info!("Listening on TCP:80...");
        if let Err(e) = socket.accept(port).await {
            #[cfg(feature = "defmt")]
            warn!("accept error: {:?}", e);
            continue;
        }
        #[cfg(feature = "defmt")]
        info!("Received connection from {:?}", socket.remote_endpoint());

        loop {
            match socket.read(req_buf).await {
                Ok(0) => {
                    #[cfg(feature = "defmt")]
                    warn!("read EOF");
                    break;
                }
                Ok(n) => {
                    #[cfg(feature = "defmt")]
                    info!(
                        "Received {}",
                        from_utf8(&req_buf[..n]).map_err(|_| "Invalid utf8 request")?
                    );

                    let mut request_line = from_utf8(&req_buf[..n])
                        .map_err(|_| "Invalid request")?
                        .split(' ');

                    if let Some(method) = request_line.next() {
                        if let Some(path) = request_line.next() {
                            route(method, path).send(resp_buf)?;
                        } else {
                            Response::InternalServerError(&[0]).send(resp_buf)?;
                        }
                    } else {
                        Response::InternalServerError(&[0]).send(resp_buf)?;
                    }

                    if let Err(e) = socket.write(resp_buf).await {
                        #[cfg(feature = "defmt")]
                        warn!("write error: {:?}", e);
                        break;
                    }
                }
                Err(e) => {
                    #[cfg(feature = "defmt")]
                    warn!("read error: {:?}", e);
                    break;
                }
            }
        }
    }
}
