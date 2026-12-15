use std::error::Error;
use std::fs;
use std::net::UdpSocket;
use std::path::PathBuf;
use std::time::{Duration, Instant};

struct DualSenseSysfs {
    rgb_intensity_path: PathBuf,
    rgb_brightness_path: PathBuf,
    player_led_paths: Vec<PathBuf>,
}

impl DualSenseSysfs {
    fn connect() -> Result<Self, Box<dyn Error>> {
        let mut rgb_dir: Option<PathBuf> = None;
        let mut player_led_paths: Vec<PathBuf> = Vec::new();

        for entry in fs::read_dir("/sys/class/leds")? {
            let path = entry?.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };

            if name.ends_with(":rgb:indicator") {
                rgb_dir = Some(path);
            } else if name.contains(":white:player-") {
                player_led_paths.push(path.join("brightness"));
            }
        }

        let rgb_dir = rgb_dir.ok_or(
            "DualSense RGB sysfs node not found under /sys/class/leds (is the controller connected?)",
        )?;
        player_led_paths.sort();

        let rgb_intensity_path = rgb_dir.join("multi_intensity");
        let rgb_brightness_path = rgb_dir.join("brightness");

        // Enable master RGB brightness
        fs::write(&rgb_brightness_path, "255")?;

        println!(
            "DualSense sysfs LEDs connected! (RGB: {}, Player LEDs: {})",
            rgb_dir.display(),
            player_led_paths.len()
        );

        Ok(Self {
            rgb_intensity_path,
            rgb_brightness_path,
            player_led_paths,
        })
    }

    fn set_lightbar(&self, r: u8, g: u8, b: u8) {
        let _ = fs::write(&self.rgb_intensity_path, format!("{r} {g} {b}"));
        let brightness = if r == 0 && g == 0 && b == 0 { "0" } else { "255" };
        let _ = fs::write(&self.rgb_brightness_path, brightness);
    }

    fn set_player_leds(&self, mask: u8) {
        for (i, path) in self.player_led_paths.iter().enumerate() {
            let on = ((mask >> i) & 1) == 1;
            let _ = fs::write(path, if on { "1" } else { "0" });
        }
    }

    fn turn_off(&self) {
        self.set_lightbar(0, 0, 0);
        self.set_player_leds(0);
    }
}

struct Telemetry {
    is_race_on: bool,
    idle_rpm: f32,
    max_rpm: f32,
    current_rpm: f32,
    gear: u8,
}

fn parse_forza_packet(buf: &[u8]) -> Option<Telemetry> {
    if buf.len() < 320 {
        return None;
    }

    let is_race_on = i32::from_le_bytes(buf[0..4].try_into().ok()?) == 1;
    let max_rpm = f32::from_le_bytes(buf[8..12].try_into().ok()?);
    let idle_rpm = f32::from_le_bytes(buf[12..16].try_into().ok()?);
    let current_rpm = f32::from_le_bytes(buf[16..20].try_into().ok()?);
    // FH6 Gear offset: 0 = Reverse, 1..10 = Forward gears, 11 = Neutral / mid-shift clutch
    let gear = buf[319];

    Some(Telemetry {
        is_race_on,
        idle_rpm,
        max_rpm,
        current_rpm,
        gear,
    })
}

fn rpm_to_rgb(ratio: f32, blink_on: bool) -> (u8, u8, u8) {
    if ratio >= 0.93 {
        if blink_on {
            (255, 0, 0)
        } else {
            (0, 0, 40)
        }
    } else if ratio < 0.50 {
        let t = ratio / 0.50;
        ((255.0 * t) as u8, 255, 0)
    } else {
        let t = (ratio - 0.50) / 0.43;
        (255, (255.0 * (1.0 - t.clamp(0.0, 1.0))) as u8, 0)
    }
}
// 0 = ON, x = OFF
fn gear_to_mask(gear: u8) -> Option<u8> {
    match gear {
        0 => Some(0x00),                // xxxxxxx
        1 => Some(0x04),                // xxxOxxx
        2 => Some(0x0A),                // xxOxOxx
        3 => Some(0x15),                // xOxOxOx
        4 => Some(0x1B),                // OxOxOxO
        5 => Some(0x10),                // xOxxxOx
        6 => Some(0x10 | 0x0A),         // x00x00x
        7 => Some(0x10 | 0x0A | 0x04),  // x00000x
        8..=10 => Some(0x1B | 0x15),    // 0000000
        11 => None,              // Neutral / mid-shift clutch: keep previous gear
        _ => Some(0),
    }
}

pub fn run(bind_addr: &str) -> Result<(), Box<dyn Error>> {
    let ds = DualSenseSysfs::connect()?;
    let socket = UdpSocket::bind(bind_addr)?;
    socket.set_read_timeout(Some(Duration::from_millis(250)))?;

    let mut buf = [0u8; 512];
    let mut last_blink = Instant::now();
    let mut blink_state = true;
    let mut leds_active = false;
    let mut last_rgb: Option<(u8, u8, u8)> = None;
    let mut last_mask: Option<u8> = None;

    println!("Listening for FH6 telemetry on {bind_addr}...");

    loop {
        match socket.recv_from(&mut buf) {
            Ok((amt, _)) => {
                if let Some(data) = parse_forza_packet(&buf[..amt]) {
                    if !data.is_race_on || data.max_rpm <= data.idle_rpm {
                        if leds_active {
                            ds.turn_off();
                            leds_active = false;
                            last_rgb = None;
                            last_mask = None;
                        }
                        continue;
                    }

                    // 1. Gear LEDs (only write when gear changes)
                    if let Some(mask) = gear_to_mask(data.gear) {
                        if last_mask != Some(mask) {
                            ds.set_player_leds(mask);
                            last_mask = Some(mask);
                        }
                    }

                    // 2. RGB Lightbar tachometer
                    if last_blink.elapsed() >= Duration::from_millis(70) {
                        blink_state = !blink_state;
                        last_blink = Instant::now();
                    }

                    let span = (data.max_rpm - data.idle_rpm).max(1.0);
                    let ratio = ((data.current_rpm - data.idle_rpm) / span).clamp(0.0, 1.0);
                    let rgb = rpm_to_rgb(ratio, blink_state);

                    if last_rgb != Some(rgb) {
                        ds.set_lightbar(rgb.0, rgb.1, rgb.2);
                        last_rgb = Some(rgb);
                    }

                    leds_active = true;
                }
            }
            Err(_) => {
                if leds_active {
                    ds.turn_off();
                    leds_active = false;
                    last_rgb = None;
                    last_mask = None;
                }
            }
        }
    }
}