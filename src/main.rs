use dualsense_controller::DualSense;
use std::net::UdpSocket;
use std::time::{Duration, Instant};

struct Telemetry {
    is_race_on: bool,
    idle_rpm: f32,
    max_rpm: f32,
    current_rpm: f32,
}

fn parse_forza_packet(buf: &[u8]) -> Option<Telemetry> {
    if buf.len() < 20 {
        return None;
    }

    let is_race_on = i32::from_le_bytes(buf[0..4].try_into().ok()?) == 1;
    let max_rpm = f32::from_le_bytes(buf[8..12].try_into().ok()?);
    let idle_rpm = f32::from_le_bytes(buf[12..16].try_into().ok()?);
    let current_rpm = f32::from_le_bytes(buf[16..20].try_into().ok()?);

    Some(Telemetry {
        is_race_on,
        idle_rpm,
        max_rpm,
        current_rpm,
    })
}

fn rpm_to_rgb(ratio: f32, blink_on: bool) -> (u8, u8, u8) {
    if ratio >= 0.93 {
        if blink_on { (255, 0, 0) } else { (0, 0, 40) }
    } else if ratio < 0.50 {
        let t = ratio / 0.50;
        ((255.0 * t) as u8, 255, 0)
    } else {
        let t = (ratio - 0.50) / 0.43;
        (255, (255.0 * (1.0 - t.clamp(0.0, 1.0))) as u8, 0)
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut controller = DualSense::run()?;
    println!("DualSense controller connected.");
    let socket = UdpSocket::bind("127.0.0.1:5300")?;
    println!("Listening for telemetry on {:?}", socket.local_addr()?);
    socket.set_read_timeout(Some(Duration::from_millis(250)))?;

    let mut buf = [0u8; 512];
    let mut last_blink = Instant::now();
    let mut blink_state = true;
    let mut leds_active = false;

    loop {
        controller.update_input();

        match socket.recv_from(&mut buf) {
            Ok((amt, _)) => {
                if let Some(data) = parse_forza_packet(&buf[..amt]) {
                    if !data.is_race_on || data.max_rpm <= data.idle_rpm {
                        if leds_active {
                            controller.set_led_color(0, 0, 0);
                            leds_active = false;
                        }
                        continue;
                    }

                    if last_blink.elapsed() >= Duration::from_millis(55) {
                        blink_state = !blink_state;
                        last_blink = Instant::now();
                    }

                    let span = (data.max_rpm - data.idle_rpm).max(1.0);
                    let ratio = ((data.current_rpm - data.idle_rpm) / span).clamp(0.0, 1.0);
                    let (r, g, b) = rpm_to_rgb(ratio, blink_state);

                    controller.set_led_color(r, g, b);
                    leds_active = true;
                }
            }
            Err(_) => {
                if leds_active {
                    controller.set_led_color(0, 0, 0);
                    leds_active = false;
                }
            }
        }
    }
}