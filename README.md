# tiny-cpu

Small emulation project in rust that turned into a CHIP 8 emulator. It currently only supports COSMAC 1977 roms (no quirks)

Run it using nix flake (nix develop) and cargo run -- <path to .ch8 rom>

There are some test roms in roms/
* Note the dino game was a rom found from [johnearnest chip 8 archive](https://johnearnest.github.io/chip8Archive/), not every game here will run as the catalog has roms for other variants of the chip8 with certain quirks enabled/disabled.


## IBM logo

<p align="center">
  <img src="docs/ibm_logo.png" alt="ibm logo" width="500">
</p>

## Dino game

<p align="center">
  <img src="docs/dinogame.gif" alt="dinogame.gif" width="500">
</p>
