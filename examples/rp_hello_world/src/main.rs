#![no_std]
#![no_main]
#![allow(async_fn_in_trait)]

use cyw43::JoinOptions;
use cyw43_pio::{DEFAULT_CLOCK_DIVIDER, PioSpi};
use defmt::{Format, error, info, println, unwrap, warn};
use embassy_executor::Spawner;
use embassy_net::{Config, StackResources};
use embassy_rp::{
    bind_interrupts,
    clocks::RoscRng,
    gpio::{Level, Output},
    pac::i2c::regs::IcClrRdReq,
    peripherals::{DMA_CH0, PIO0},
    pio::{InterruptHandler, Pio},
};
use peaweb::{Response, app};
use static_cell::StaticCell;
use {defmt_rtt as _, panic_probe as _};

const WIFI_NETWORK: &str = "changeme"; // change to your network SSID
const WIFI_PASSWORD: &str = "changeme"; // change to your network password

static INDEX: &[u8] = include_bytes!("index.html");
static STYLE: &[u8] = include_bytes!("style.css");
static WRONG: &[u8] = include_bytes!("wrong.html");

const BUF_SIZE: usize = 4096;

bind_interrupts!(struct Irqs {
    PIO0_IRQ_0 => InterruptHandler<PIO0>;
});

#[embassy_executor::task]
async fn cyw43_task(
    runner: cyw43::Runner<'static, Output<'static>, PioSpi<'static, PIO0, 0, DMA_CH0>>,
) -> ! {
    runner.run().await
}

#[embassy_executor::task]
async fn net_task(mut stack: embassy_net::Runner<'static, cyw43::NetDriver<'static>>) -> ! {
    stack.run().await
}

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    info!("Hello World!");

    let pac = embassy_rp::init(Default::default());
    let mut rng = RoscRng;

    let fw = include_bytes!("../cyw43-firmware/43439A0.bin");
    let clm = include_bytes!("../cyw43-firmware/43439A0_clm.bin");

    let pwr = Output::new(pac.PIN_23, Level::Low);
    let cs = Output::new(pac.PIN_25, Level::High);
    let mut pio = Pio::new(pac.PIO0, Irqs);
    let spi = PioSpi::new(
        &mut pio.common,
        pio.sm0,
        DEFAULT_CLOCK_DIVIDER,
        pio.irq0,
        cs,
        pac.PIN_24,
        pac.PIN_29,
        pac.DMA_CH0,
    );

    static STATE: StaticCell<cyw43::State> = StaticCell::new();
    let state = STATE.init(cyw43::State::new());
    let (net_device, mut control, runner) = cyw43::new(state, pwr, spi, fw).await;
    spawner.must_spawn(cyw43_task(runner));

    control.init(clm).await;
    control
        .set_power_management(cyw43::PowerManagementMode::PowerSave)
        .await;

    let config = Config::dhcpv4(Default::default());

    // Generate random seed
    let seed = rng.next_u64();

    // Init network stack
    static RESOURCES: StaticCell<StackResources<3>> = StaticCell::new();
    let (stack, runner) = embassy_net::new(
        net_device,
        config,
        RESOURCES.init(StackResources::new()),
        seed,
    );

    spawner.must_spawn(net_task(runner));
    while let Err(err) = control
        .join(WIFI_NETWORK, JoinOptions::new(WIFI_PASSWORD.as_bytes()))
        .await
    {
        info!("join failed: {:?}", err.status);
    }

    info!("waiting for link...");
    stack.wait_link_up().await;

    info!("waiting for DHCP...");
    stack.wait_config_up().await;

    // And now we can use it!
    info!("Stack is up!");

    let mut rx_buf = [0; BUF_SIZE];
    let mut tx_buf = [0; BUF_SIZE];
    let mut req_buf = [0; BUF_SIZE];
    let mut resp_buf = [0; BUF_SIZE];

    app(
        stack,
        &mut rx_buf,
        &mut tx_buf,
        &mut req_buf,
        &mut resp_buf,
        80,
        |method, path| match method {
            "GET" => match path {
                "/" => Response::Ok(INDEX),
                "style.css" => Response::Ok(STYLE),
                _ => Response::NotFound(WRONG),
            },
            _ => Response::NotAllowed(WRONG),
        },
    )
    .await
    .unwrap();
}
