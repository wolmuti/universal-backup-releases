#!/bin/bash
# Crea dischi di prova con NTFS (anche compresso, sparso e frammentato), ext4, FAT32 ed exFAT, e verifica che i file letti
# dal backup dell'immagine siano identici agli originali. Da root: monta i dischi di prova. Servono ntfs-3g, exfatprogs, exfat-fuse, attr.
set -euo pipefail
cd "$(dirname "$0")/../src-tauri"
W=${W:-/tmp/ub-immagini}
prova() { for d in gpt mbr; do UB_IMMAGINE=$W/$d.img UB_ORIGINALI=$W/$d.originali cargo test -q -p motore --release --test motore -- --ignored --nocapture file_dentro_immagini_vere; done; }
# "SOLO_PROVA=1" riusa i dischi già creati.
[ -z "${SOLO_PROVA:-}" ] || { prova; exit; }
rm -rf "$W"; mkdir -p "$W/m"
L=(); trap 'mountpoint -q "$W/m" && umount "$W/m"; for l in "${L[@]}"; do losetup -d "$l"; done' EXIT
riempi() { # cartella, "ntfs" se può avere i file particolari
  mkdir -p "$1/Documenti/Fatture 2026/più giù" "$1/vuota"
  echo "ciao" >"$1/Documenti/perché no.txt"; : >"$1/zero.dat"
  head -c 9000000 /dev/urandom >"$1/Documenti/Fatture 2026/grande.bin"
  head -c 700 /dev/urandom >"$1/Documenti/Fatture 2026/più giù/piccolo.bin"
  seq 1 200000 >"$1/numeri.txt"
  mkdir "$1/molti"; for i in $(seq 1 700); do echo "$i" >"$1/molti/un nome di file abbastanza lungo $i.txt"; done
  # Buchi e scritture alternate, per avere file frammentati.
  for i in $(seq 1 60); do head -c 70000 /dev/urandom >>"$1/uno.bin"; head -c 5000 /dev/urandom >>"$1/due.bin"; done
  touch -d "2021-03-04 05:06:08" "$1/numeri.txt"
}
disco() { # nome, schema sfdisk, tipi in ordine ("-" = saltata)
  local img=$W/$1.img l n=0 p; truncate -s 700M "$img"; echo "$2" | sfdisk -q "$img"; shift 2
  while read -r inizio settori; do
    p=${1:--}; shift || true
    if [ "$p" != - ]; then
      l=$(losetup -f --show -o $((inizio * 512)) --sizelimit $((settori * 512)) "$img"); L+=("$l")
      case $p in
        ntfs) mkfs.ntfs -q -Q -L "Dati di Anna" "$l" >/dev/null; mount -t ntfs-3g -o compression "$l" "$W/m" ;;
        ext4) mkfs.ext4 -q -L dati "$l"; mount "$l" "$W/m" ;;
        fat) mkfs.vfat -F 32 -n CHIAVE "$l" >/dev/null ;;
        exfat) mkfs.exfat -q -L CHIAVETTA "$l"; mount.exfat-fuse "$l" "$W/m" >/dev/null 2>&1 ;;
      esac
      O=$W/$(basename "$img" .img).originali/$n; mkdir -p "$O"
      if [ "$p" = fat ]; then
        riempi "$O"; LC_ALL=C.UTF-8 mcopy -s -m -i "$l" "$O"/* ::
      else
        riempi "$W/m"
        if [ "$p" = ntfs ]; then
          mkdir "$W/m/compressi"; setfattr -h -v 0x00080000 -n system.ntfs_attrib "$W/m/compressi"
          seq 1 300000 >"$W/m/compressi/testo.txt"; head -c 3000000 /dev/urandom >"$W/m/compressi/caso.bin"
          (head -c 200000 /dev/zero; seq 1 9000; head -c 100000 /dev/urandom; head -c 500000 /dev/zero) >"$W/m/compressi/misto.bin"
          truncate -s 5000000 "$W/m/sparso.bin"; echo fine >>"$W/m/sparso.bin"
          # Riempie il disco a scacchiera, così il file seguente finisce in migliaia di pezzi.
          mkdir "$W/m/scacchi"; for i in $(seq 1 9000); do printf '%4096s' x >"$W/m/scacchi/$i"; done
          head -c 400M /dev/zero >"$W/m/tappo" 2>/dev/null || true
          for i in $(seq 1 2 9000); do rm "$W/m/scacchi/$i"; done
          head -c 17000000 /dev/urandom >"$W/m/frammentato.bin" || true
          rm -rf "$W/m/tappo" "$W/m/scacchi"
        fi
        sync; cp -a "$W/m/." "$O/"; umount "$W/m"
      fi
    fi
    n=$((n + 1))
  done < <(sfdisk -J "$img" | python3 -c 'import json,sys
for p in json.load(sys.stdin)["partitiontable"]["partitions"]:
  if p.get("type") not in ("5","f"): print(p["start"],p["size"])')
}
disco gpt $'label: gpt\nsize=100M\nsize=100M,type=L\nsize=10M\nsize=450M' fat exfat - ntfs
disco mbr $'label: dos\nsize=200M,type=7\ntype=5\nsize=120M,type=83\nsize=100M,type=c' - ext4 fat
prova
