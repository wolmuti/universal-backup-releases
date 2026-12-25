#!/bin/bash
# Crea l'immagine ISO avviabile di disaster recovery (BIOS, UEFI e Secure Boot). Va eseguito come root su Ubuntu.
# Uso: crea-iso.sh base            prepara il sistema minimo (una volta sola)
#      crea-iso.sh iso FILE.deb    installa il programma e genera la ISO
#      crea-iso.sh avvio           rifà solo il menu di avvio e la ISO
# Servono: debootstrap squashfs-tools xorriso mtools grub-pc-bin grub-common shim-signed grub-efi-amd64-signed dosfstools
set -euo pipefail
QUI=$(cd "$(dirname "$0")" && pwd)
LAVORO=${LAVORO:-/var/tmp/ub-iso}
R=$LAVORO/radice
MIRROR=${MIRROR:-http://archive.ubuntu.com/ubuntu}
VERSIONE=$(sed -n 's/.*"version": "\(.*\)".*/\1/p' "$QUI/../package.json" | head -1)

smonta() { for d in dev/pts dev proc sys; do mountpoint -q "$R/$d" && umount -l "$R/$d" || true; done; }
monta() { mount -t proc proc "$R/proc"; mount -t sysfs sys "$R/sys"; mount --bind /dev "$R/dev"; mount --bind /dev/pts "$R/dev/pts"; }
trap smonta EXIT
dentro() { chroot "$R" env -i HOME=/root PATH=/usr/sbin:/usr/bin:/sbin:/bin DEBIAN_FRONTEND=noninteractive LC_ALL=C.UTF-8 http_proxy="${http_proxy:-}" https_proxy="${https_proxy:-}" "$@"; }

base() {
  mkdir -p "$LAVORO"
  [ -x "$R/bin/bash" ] || debootstrap --variant=minbase --components=main,universe noble "$R" "$MIRROR"
  printf 'deb %s noble main universe\ndeb %s noble-updates main universe\ndeb %s noble-security main universe\n' "$MIRROR" "$MIRROR" "$MIRROR" > "$R/etc/apt/sources.list"
  echo universal-backup > "$R/etc/hostname"
  printf '#!/bin/sh\nexit 101\n' > "$R/usr/sbin/policy-rc.d"; chmod +x "$R/usr/sbin/policy-rc.d"
  monta
  dentro apt-get update -q
  dentro apt-get install -yq --no-install-recommends linux-image-generic casper initramfs-tools zstd systemd-sysv dbus-x11 locales sudo \
    xserver-xorg-core xserver-xorg-input-libinput xserver-xorg-video-fbdev xserver-xorg-video-vesa xinit x11-xserver-utils xkb-data keyboard-configuration \
    openbox tint2 pcmanfm gvfs language-pack-gnome-it-base network-manager network-manager-gnome wpasupplicant zenity xterm adwaita-icon-theme fonts-dejavu-core fonts-inter \
    cifs-utils nfs-common ntfs-3g exfatprogs dosfstools e2fsprogs btrfs-progs xfsprogs lvm2 cryptsetup gparted gdisk smartmontools pciutils usbutils iproute2 iputils-ping ca-certificates e2fsprogs
  dentro locale-gen it_IT.UTF-8 en_GB.UTF-8
  # La grafica usa la modalità compatibile (nomodeset): restano solo i firmware di rete e i microcodici.
  find "$R/lib/firmware" -mindepth 1 -maxdepth 1 ! -name 'iwlwifi*' ! -name 'rt*' ! -name 'ath*' ! -name 'mediatek' ! -name 'mt7*' ! -name 'brcm' ! -name 'cypress' ! -name 'bnx2*' ! -name 'tigon' \
    ! -name 'e100' ! -name 'intel*' ! -name 'amd-ucode' ! -name 'regulatory*' ! -name 'mrvl' ! -name 'qca' ! -name 'cxgb*' ! -name 'qed' ! -name '[0-9]*' -exec rm -rf {} +
  dentro apt-get clean
}

iso() {
  local deb=$1 I=$LAVORO/iso
  smonta; monta
  cp "$deb" "$R/tmp/ub.deb"
  dentro apt-get update -q
  dentro apt-get install -yq --no-install-recommends --reinstall /tmp/ub.deb; rm "$R/tmp/ub.deb"
  dentro apt-get clean
  cp -r "$QUI/file/." "$R/"
  chmod 755 "$R"/usr/local/bin/ub-*
  mkdir -p "$R/usr/share/ub" "$R/var/crash"; cp "$QUI/../src/assets/wolmuti.png" "$R/usr/share/ub/"
  dentro systemctl enable ub-schermo.service NetworkManager.service
  dentro systemctl set-default multi-user.target
  dentro systemctl mask getty@tty1.service apt-daily.timer apt-daily-upgrade.timer casper-md5check.service
  sed -i 's/^export HOST=.*/export HOST="disaster-recovery"/; s/^# export FLAVOUR=.*/export FLAVOUR="universal-backup"/' "$R/etc/casper.conf"
  dentro update-initramfs -u
  touch "$R/etc/.updated" "$R/var/.updated"   # evita i lavori da primo avvio (ldconfig, catalogo dei registri)
  : > "$R/etc/machine-id"; rm -rf "$R"/var/lib/apt/lists/* "$R"/var/log/*.log "$R"/root/.cache
  smonta

  rm -rf "$I"; mkdir -p "$I/casper"
  cp "$(ls "$R"/boot/vmlinuz-* | tail -1)" "$I/casper/vmlinuz"
  cp "$(ls "$R"/boot/initrd.img-* | tail -1)" "$I/casper/initrd"
  mksquashfs "$R" "$I/casper/filesystem.squashfs" -comp zstd -Xcompression-level "${LIVELLO:-19}" -noappend -no-progress -e boot -wildcards -e 'usr/share/doc/*' 'usr/share/man/*' > /dev/null
  du -sx --block-size=1 "$R" | cut -f1 > "$I/casper/filesystem.size"
  avvio
}

# Menu di avvio e file ISO (si può ripetere da solo, senza ricomprimere il sistema).
avvio() {
  local I=$LAVORO/iso
  mkdir -p "$I/boot/grub" "$I/EFI/boot"
  cp "$QUI/../legal/LICENZA-LICENSE.txt" "$I/"
  cat > "$I/boot/grub/grub.cfg" <<G
set timeout=10
set default=0
if loadfont /boot/grub/fonts/unicode.pf2; then set gfxmode=auto; insmod all_video; insmod gfxterm; terminal_output gfxterm; fi
set menu_color_normal=light-gray/black
set menu_color_highlight=black/light-cyan
menuentry "Universal Backup by wolmuti - Disaster recovery (Italiano)" { linux /casper/vmlinuz boot=casper noprompt noswap nomodeset quiet ub.lingua=it ---
initrd /casper/initrd }
menuentry "Universal Backup by wolmuti - Disaster recovery (English)" { linux /casper/vmlinuz boot=casper noprompt noswap nomodeset quiet ub.lingua=en ---
initrd /casper/initrd }
menuentry "Grafica nativa / Native graphics (Italiano)" { linux /casper/vmlinuz boot=casper noprompt noswap quiet ub.lingua=it ---
initrd /casper/initrd }
G
  mkdir -p "$I/boot/grub/fonts"; cp /usr/share/grub/unicode.pf2 "$I/boot/grub/fonts/"
  # UEFI con Secure Boot: shim e GRUB firmati da Canonical. GRUB cerca il suo file in /boot/grub/ o /EFI/ubuntu/.
  cp /usr/lib/shim/shimx64.efi.signed.latest "$I/EFI/boot/bootx64.efi" 2>/dev/null || cp /usr/lib/shim/shimx64.efi.signed "$I/EFI/boot/bootx64.efi"
  cp /usr/lib/shim/mmx64.efi "$I/EFI/boot/mmx64.efi"
  cp /usr/lib/grub/x86_64-efi-signed/gcdx64.efi.signed "$I/EFI/boot/grubx64.efi"
  local E=$LAVORO/efi.img
  rm -f "$E"; truncate -s 12M "$E"; mkfs.vfat -n UBEFI "$E" > /dev/null
  mmd -i "$E" ::EFI ::EFI/boot; mcopy -i "$E" "$I"/EFI/boot/* ::EFI/boot/
  local M="linux normal configfile iso9660 biosdisk search search_label ls echo test all_video gfxterm font part_gpt part_msdos"
  grub-mkstandalone -O i386-pc -o "$LAVORO/core.img" --install-modules="$M memdisk tar" --modules="$M" --locales="" --fonts="" "boot/grub/grub.cfg=$QUI/avvio-bios.cfg"
  cat /usr/lib/grub/i386-pc/cdboot.img "$LAVORO/core.img" > "$I/boot/grub/bios.img"
  local out="${USCITA:-$LAVORO}/UniversalBackup_${VERSIONE}_DisasterRecovery.iso"
  xorriso -as mkisofs -quiet -iso-level 3 -full-iso9660-filenames -volid "UNIVERSAL_BACKUP" \
    -eltorito-boot boot/grub/bios.img -no-emul-boot -boot-load-size 4 -boot-info-table --eltorito-catalog boot/grub/boot.cat \
    --grub2-boot-info --grub2-mbr /usr/lib/grub/i386-pc/boot_hybrid.img \
    -eltorito-alt-boot -e --interval:appended_partition_2:all:: -no-emul-boot -append_partition 2 0xef "$E" -output "$out" "$I"
  ls -la "$out"
}
"$@"
