# charge-threshold

Pengatur batas pengisian baterai Lenovo untuk Windows. GUI (eframe/egui) plus CLI kecil. Aplikasi menulis konfigurasi ke registry Lenovo dan mengirim IOCTL ke driver kernel `IBMPmDrv`, jadi pengaturan tetap berlaku setelah reboot tanpa aplikasi harus berjalan.

## Fitur

- GUI: status aktif/nonaktif, slider batas berhenti & mulai, preset cepat 60 / 70 / 80 / 90%.
- CLI: `status`, `on <stop> <start>`, `off`.
- Setting dipersistensikan di registry `HKLM\SOFTWARE\WOW6432Node\Lenovo\PWRMGRV\ConfKeys\Data\<battery-key>`.
- Mode auto (`off`): batas dilepas, baterai mengisi sampai 100%.

## Status di mesin ini

| Item | Nilai |
|---|---|
| Driver `IBMPmDrv` | RUNNING |
| Battery key | `X4XP92LJ3P6` |
| `ChargeStopPercentage` | 95 |
| `ChargeStartPercentage` | 80 |
| `ChargeStopControl` | 0 (mati / mode auto) |
| `ChargeStartControl` | 0 (mati / mode auto) |

Kalau baterai tetap berhenti di 95% setelah `off`, **restart laptop**. Firmware Lenovo menahan batas lama sampai driver di-reload; setelah restart pengisian lanjut ke 100%.

## Build

Proyek memakai toolchain GNU (`stable-x86_64-pc-windows-gnu`), bukan MSVC — Visual Studio C++ Build Tools tidak terpasang di mesin ini, dan `link.exe` yang ada di PATH adalah milik Git, bukan linker MSVC.

Toolchain GNU butuh `dlltool.exe` (binutils MinGW) yang tidak ikut dipasang rustup.

### Prasyarat

1. Rust toolchain GNU:
   ```bash
   rustup install stable-x86_64-pc-windows-gnu
   rustup default stable-x86_64-pc-windows-gnu
   ```
2. [w64devkit](https://github.com/skeeto/w64devkit) — menyediakan `dlltool.exe`, `gcc`, dan `ld`.

### Langkah build

```bash
# 1. Ekstrak w64devkit (self-extracting 7z); hasil di W64DevKit/w64devkit/bin
/c/System/Tools/w64devkit.7z.exe -y -o/c/System/Tools/W64DevKit

# 2. Masukkan bin ke PATH — dlltool harus terlihat oleh rustc
export PATH="/c/System/Tools/W64DevKit/w64devkit/bin:$PATH"
which dlltool

# 3. Salin libgcc_eh.a ke lib w64devkit; linker tidak mencarinya di sysroot rustup
cp "$HOME/.rustup/toolchains/stable-x86_64-pc-windows-gnu/lib/rustlib/x86_64-pc-windows-gnu/lib/self-contained/libgcc_eh.a" \
   /c/System/Tools/W64DevKit/w64devkit/lib/

# 4. Build
cargo build
```

Binary: `target/debug/charge-threshold.exe`.

### Kalau pindah shell / sesi baru

PATH di atas hanya berlaku per sesi. Build dari shell baru akan gagal dengan `error calling dlltool 'dlltool.exe': program not found`. Ekspor ulang PATH-nya, atau daftarkan permanen:

```powershell
[Environment]::SetEnvironmentVariable(
  "Path",
  [Environment]::GetEnvironmentVariable("Path", "User") + ";C:\System\Tools\W64DevKit\w64devkit\bin",
  "User")
```

## Penggunaan

```bash
# GUI
./target/debug/charge-threshold.exe

# CLI
./target/debug/charge-threshold.exe status        # battery=... enabled=... start=... stop=...
./target/debug/charge-threshold.exe on 80 75      # aktif: berhenti di 80%, mulai lagi di 75%
./target/debug/charge-threshold.exe off           # mati: mode auto, isi sampai 100%
```

## Catatan

- Menulis ke `HKLM` dan membuka `\.\IBMPmDrv` butuh hak **administrator**. Tanpa itu registry gagal ditulis dan IOCTL ditolak.
- `off` tetap menyimpan `ChargeStopPercentage` lama di registry (95 pada mesin ini); nilai itu diabaikan karena `ChargeStopControl = 0`.
- Setting bertahan setelah reboot; aplikasi tidak perlu berjalan terus.
- Cek kapasitas baterai dari PowerShell:
  ```powershell
  Get-CimInstance Win32_Battery | Select-Object EstimatedChargeRemaining, BatteryStatus
  ```
  `BatteryStatus = 2` berarti tersambung AC.
