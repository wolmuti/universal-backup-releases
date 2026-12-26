#!/bin/bash
# Clona dischi con registri e configurazioni di avvio di Windows veri e controlla che cosa cambia nella copia. Da root.
# REGISTRI: cartella con BCD, SYSTEM_B(.LOG1,.LOG2) e SYSTEM_2 (dati di prova del progetto regipy). Servono ntfs-3g, gdisk, mtools, libhivex-bin, libwin-hivex-perl.
set -euo pipefail
cd "$(dirname "$0")/../src-tauri"
REGISTRI=${REGISTRI:?}; W=${W:-/tmp/ub-clone}
rm -rf "$W"; mkdir -p "$W/m"
cargo build -q --release -p motore --example clona; CLONA=target/release/examples/clona
L=""; trap 'mountpoint -q "$W/m" && umount "$W/m"; [ -z "$L" ] || losetup -d "$L"' EXIT
monta() { L=$(losetup -f --show -o $(($2 * 512)) --sizelimit $(($3 * 512)) "$1"); mount -t ntfs-3g ${4:-} "$L" "$W/m"; }
smonta() { umount "$W/m"; losetup -d "$L"; L=""; }
ok() { echo "OK   $1"; }; ko() { echo "KO   $1"; exit 1; }
uguale() { [ "$2" = "$3" ] && ok "$1" || ko "$1: «$2» invece di «$3»"; }
windows() { # cartella, SYSTEM
  mkdir -p "$1/Windows/System32/config"; cp "$REGISTRI/$2" "$1/Windows/System32/config/SYSTEM"
  for x in LOG1 LOG2; do [ ! -e "$REGISTRI/$2.$x" ] || cp "$REGISTRI/$2.$x" "$1/Windows/System32/config/SYSTEM.$x"; done
  (printf hibr; head -c 100000 /dev/urandom) >"$1/hiberfil.sys"; seq 1 100000 >"$1/numeri.txt"
}
esporta() { hivexregedit --export "$1" "$2"; }

echo "== GPT, UEFI, copia più grande"
D=376E5397-7D1F-4E4F-A668-5A62C1269E60; E=24E0E103-9BC2-477E-A5E2-3E42D2BB134F; C=09931F21-7FAF-44A9-81D8-1E73C14B9EAF
truncate -s 400M "$W/a.img"
sgdisk -Z "$W/a.img" >/dev/null 2>&1 || true
sgdisk -U $D -n1:2048:+100M -t1:ef00 -u1:$E -n2:0:+16M -t2:0c01 -n3:0:+250M -t3:0700 -u3:$C "$W/a.img" >/dev/null
mformat -i "$W/a.img@@1M" -T 204800 -h 64 -s 32 -F ::; mmd -i "$W/a.img@@1M" ::EFI ::EFI/Microsoft ::EFI/Microsoft/Boot
head -c 700000 /dev/urandom >"$W/bootmgfw.efi"; mcopy -i "$W/a.img@@1M" "$W/bootmgfw.efi" "$REGISTRI/BCD" ::EFI/Microsoft/Boot/
P3=$((2048 + 204800 + 32768)); N3=512000
L=$(losetup -f --show -o $((P3 * 512)) --sizelimit $((N3 * 512)) "$W/a.img"); mkfs.ntfs -q -Q "$L" >/dev/null 2>&1; losetup -d "$L"
monta "$W/a.img" $P3 $N3; windows "$W/m" SYSTEM_B; smonta
truncate -s 900M "$W/b.img"; sha256sum "$W/a.img" >"$W/prima"
$CLONA "$W/a.img" "$W/b.img" usb
sha256sum -c --quiet "$W/prima" && ok "l'originale non è cambiato" || ko "controllo fallito"
sgdisk -v "$W/b.img" | grep -q "No problems found" && ok "tabella GPT valida" || { sgdisk -v "$W/b.img"; ko GPT; }
G=$(sgdisk -p "$W/b.img" | sed -n 's/.*(GUID): //p'); [ "$G" != $D ] && ok "nuovo identificativo del disco" || ko "controllo fallito"
C2=$(sgdisk -i3 "$W/b.img" | sed -n 's/.*unique GUID: //p'); E2=$(sgdisk -i1 "$W/b.img" | sed -n 's/.*unique GUID: //p')
esa() { python3 -c 'import uuid,sys;print(",".join("%02x"%b for b in uuid.UUID(sys.argv[1]).bytes_le))' "$1"; }
mcopy -n -i "$W/b.img@@1M" ::EFI/BOOT/BOOTX64.EFI "$W/x.efi"; cmp "$W/x.efi" "$W/bootmgfw.efi" && ok "avvio UEFI da disco esterno" || ko "controllo fallito"
dd if="$W/b.img" of="$W/esp" bs=1M skip=1 count=100 status=none; fsck.vfat -n "$W/esp" >/dev/null && ok "FAT integra" || ko "controllo fallito"
mcopy -o -i "$W/b.img@@1M" ::EFI/Microsoft/Boot/BCD "$W/BCD"
esporta "$REGISTRI/BCD" '\Objects' | sed "s/$(esa $D)/$(esa "$G")/g; s/$(esa $E)/$(esa "$E2")/g" >"$W/atteso"; esporta "$W/BCD" '\Objects' >"$W/avuto"
cmp "$W/atteso" "$W/avuto" && ok "configurazione di avvio: cambiano solo gli identificativi" || ko "controllo fallito"
[ "$(grep -c "$(esa "$G")" "$W/avuto")" -ge 3 ] && ok "configurazione di avvio aggiornata" || ko "controllo fallito"
monta "$W/b.img" $P3 $N3 "-o ro"
uguale "disco C: nel registro" "$(esporta "$W/m/Windows/System32/config/SYSTEM" '\MountedDevices' | sed -n 's/.*C:"=hex(3)://p')" "44,4d,49,4f,3a,49,44,3a,$(esa "$C2")"
uguale "driver USB" "$(esporta "$W/m/Windows/System32/config/SYSTEM" '\HardwareConfig' | grep BootDriver)" '"BootDriverFlags"=dword:00000014'
uguale "sospensione azzerata" "$(head -c 4096 "$W/m/hiberfil.sys" | tr -d '\0' | wc -c)" 0
cmp "$W/m/numeri.txt" <(seq 1 100000) && ok "file intatti" || ko "controllo fallito"
for x in LOG1 LOG2; do python3 "../prove/transazioni.py" "$REGISTRI/SYSTEM_B.$x" "$W/m/Windows/System32/config/SYSTEM.$x" $C "$C2"; done
smonta
echo "== MBR, copia più piccola, dentro il computer"
truncate -s 900M "$W/c.img"; printf 'label: dos\nlabel-id: 0x273e4cfe\nstart=2048,size=700000,type=7,bootable\nstart=718848,size=409600,type=7\n' | sfdisk -q "$W/c.img"
L=$(losetup -f --show -o $((2048 * 512)) --sizelimit $((700000 * 512)) "$W/c.img"); mkfs.ntfs -q -Q "$L" >/dev/null 2>&1; losetup -d "$L"
L=$(losetup -f --show -o $((718848 * 512)) --sizelimit $((409600 * 512)) "$W/c.img"); mkfs.ntfs -q -Q "$L" >/dev/null 2>&1; losetup -d "$L"
monta "$W/c.img" 718848 409600; windows "$W/m" SYSTEM_2; mkdir "$W/m/Boot"; python3 ../prove/transazioni.py mbr "$REGISTRI/BCD" "$W/m/Boot/BCD"; smonta
truncate -s 500M "$W/d.img"; $CLONA "$W/c.img" "$W/d.img" && ko "doveva rifiutare" || ok "disco troppo piccolo rifiutato"
truncate -s 600M "$W/d.img"; $CLONA "$W/c.img" "$W/d.img"
F=$(sfdisk --disk-id "$W/d.img"); [ "$F" != 0x273e4cfe ] && ok "nuova firma $F" || ko "controllo fallito"
f=$(python3 -c 'import sys;print(",".join("%02x"%b for b in int(sys.argv[1],16).to_bytes(4,"little")))' "$F")
monta "$W/d.img" 718848 409600 "-o ro"
uguale "disco C: nel registro" "$(esporta "$W/m/Windows/System32/config/SYSTEM" '\MountedDevices' | sed -n 's/.*C:"=hex(3)://p')" "$f,00,00,f0,15,00,00,00,00"
uguale "driver USB non toccati" "$(esporta "$W/m/Windows/System32/config/SYSTEM" '\HardwareConfig' | grep BootDriver)" '"BootDriverFlags"=dword:00000000'
esporta "$W/m/Boot/BCD" '\Objects' >"$W/avuto"; grep -q "01,00,00,00,$f" "$W/avuto" && ok "configurazione di avvio aggiornata" || ko "controllo fallito"
smonta
echo FINITO
