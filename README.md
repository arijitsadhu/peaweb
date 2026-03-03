# peaWeb

Pun on raspberry pi Pico EmbAssy (Embedded Assync) WEB server.

Dead simple http web server for embedded systems running embassy and no_std and therefore no heap.

This a very basic http server.

It has just enough functionality for a microcontroler to have a simple web interface.

Was designed on a  Raspberry Pi Pico RP2040 but can be run on any microcontroler that supports embassy framework.

Can be threaded with multiple calls as with embassy TcpSocket.

Does not include TLS.

Supports defmt.

# Example
```rust
let mut rx_buf = [0; 4096];
let mut tx_buf = [0; 4096];
let mut req_buf = [0; 4096];
let mut resp_buf = [0; 4096];
let index = include_bytes!("index.html");
let style = include_bytes!("style.css");
let wrong = include_bytes!("wrong.html");
peaweb::app(
    stack,
    &mut rx_buf,
    &mut tx_buf,
    &mut req_buf,
    &mut resp_buf,
    80,
    |method, path| match method {
        "GET" => match path {
            "/" => peaweb::Response::Ok(index),
            "style.css" => peaweb::Response::Ok(style),
            _ => peaweb::Response::NotFound(wrong),
        },
        _ => peaweb::Response::NotAllowed(wrong),
    },
)
.await
.unwrap();
```
