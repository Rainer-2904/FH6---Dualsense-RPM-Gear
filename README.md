# FH6 RPM & GEAR for DualSense controller

Utility tool that uses the lightbar to display the RPM and the playerbar to display the gear you are currently in. 
***

## Build from source

Install rustup:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```
Clone the repository:
```bash
git clone https://github.com/Rainer-2904/FH6---Dualsense-RPM-Gear.git
```

Build and update binary file:

```bash
cargo install --path [path] --force
```

## Usage  
If you are planning to connect via BLUETOOTH, run:
```bash
chmod +x dualsense_udev.sh  
./dualsense_udev.sh
```
  
*Open the game, go to **SETTINGS > HUD AND GAMEPLAY**, turn on **Data Out** and set **Data Out IP Address** to **127.0.0.1:5300**  
*Connect the controller via either USB or BLUETOOTH

Run in terminal:
```bash
fht
```