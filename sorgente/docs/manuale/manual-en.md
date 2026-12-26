Universal Backup saves copies of your files to an external drive, a NAS or a network folder, and lets you get them back: a single document or everything. It works on Windows, macOS and Linux, in Italian and English.
> This is a **free BETA version**: it may contain bugs. While it is in beta always keep another copy of your data, made with a different tool.
## 1. Installing, or using it without installing
### Installer version
- **Windows 10 and 11**: open the `x64-setup.exe` file. If “Windows protected your PC” appears, press More info, then Run anyway: the program is not digitally signed yet.
- **Linux**: `sudo apt install ./file-name.deb` on Ubuntu, Debian and Mint; `sudo dnf install ./file-name.rpm` on Fedora.
- **macOS 11 or later**, Apple Silicon and Intel: open the `.dmg` file and drag Universal Backup to Applications, then open it from there.
On first launch macOS may block the program, because it is not digitally signed yet. Try to open it once, then go to System Settings, Privacy & Security, scroll down and press **Open Anyway**. You only need to do this once.
### Portable version
It is not installed and keeps its data in the `Universal Backup - dati` folder, next to the program. It is handy on a USB stick.
- **Windows**: extract the zip to a folder and open `Universal Backup portable.exe`. Keep all the files of the folder together.
- **Linux**: make the AppImage file executable (Properties, Permissions) and open it.
### Permission to read all files (Mac)
macOS protects some folders, such as Mail, Messages and Safari. To back them up open System Settings, Privacy & Security, **Full Disk Access** and turn on Universal Backup; if it is not in the list add it with the + button. In the program, Settings has a button that takes you there. Without this permission the backup skips those folders and lists them in the warnings. After a program update you may need to remove the permission and grant it again.
### First launch
Read and accept the beta terms. You can change language with the IT and EN buttons.
## 2. Creating a backup
Press **New backup** and fill in three parts: what to save, where and how, when.
![Creating a backup](lavori/nuovo 1000x1210)
### What to save
- **Folders and files**: you choose what to copy and can recover even a single file. It is the right choice for documents and photos.
- **Entire computer**: all disks, with system, programs and settings. It lets you start again from scratch, even on a new disk.
- **Disks or partitions**: tick one or more whole disks, or just the partitions you need.
![Backup of the entire computer](lavori/nuovo?origine=computer 1000x690)
With **Entire computer** the box **Exclude devices connected later** is on: USB sticks and drives you connect after creating the backup are not copied. To add one open Edit and press Include. If you clear the box, every backup copies whatever it finds connected. The drive holding the backups is always excluded.
You can also recover a single file or folder from these backups: see chapter 4.
On a **Mac** you back up folders and files: to copy everything of yours add the Home folder, the one with your user name. macOS does not let programs copy and put back the system disk. Files are saved with their dates, permissions and links, but without the coloured Finder tags.
To choose whole disks the program must be opened as administrator; after that the service runs the scheduled backups. On Windows you can keep using the computer during the copy; on Linux, for the system disk, start from the ISO. The first backup reads the whole disk, free space included, and may take hours.
### Folders and files
Add whole folders or single files. In **Exclude** write what you do not need, one per line: `*.tmp` excludes all files with that extension, `node_modules` every folder with that name.
On Windows you can also copy open files, for example the Outlook archive: turn on the shadow copy option. It works with the active service, or with the program opened as administrator.
### Where
If the destination is a NAS or a network folder, on Windows also enter user and password: the service needs them to reach it when nobody is signed in.
Choose a drive other than the computer's own. Two backups are even better: one on a drive you keep disconnected and one in another place.
### Which type to choose
- **Full**: copies everything every time. Simple, but it uses a lot of space.
- **Incremental**: copies only what changed since the last backup. It is the fastest and suits almost every case.
- **Differential**: copies what changed since the last full. It uses more space, but restoring needs only two backups.
The first backup is always full. “New full every” sets after how many backups to make another one; “Fulls to keep” sets how many to keep. The oldest are deleted together with the backups that depend on them.
### Encrypted backups
With **Encrypt the backup with a password** the data, the file names and the index are encrypted (AES-256) before being written. You choose it when you create the backup.
> Without the password nobody can recover the data, not even wolmuti. Write it down away from the computer.
### Immutable backups
With **Immutable backups** each copy cannot be changed or deleted for the days you choose: the program does not touch it and asks the operating system to lock its files. It is an extra defence against mistakes and viruses. An administrator of the computer can still remove the lock, and some drives (for example FAT32 and exFAT) do not support it: also keep a copy on a disconnected drive.
### When
Choose how often to run the backup: every few minutes (at least 5), every few hours, every day, on the days you want or every month. If the computer is off at that time, it runs as soon as possible. If the drive is not connected it tries again after one hour.
### The always-on service
When you save the first scheduled backup the program activates a **service** that starts with the computer and runs the backups even when the program is closed.
- **Windows**: the Windows permission prompt appears, press Yes. Backups run even if nobody is signed in. Windows asks again when you change what to save, where, or which commands to run: the service only runs what you have authorised.
- **Linux**: the service starts at power-on, if the system allows it; otherwise after you sign in.
- **macOS**: the service starts when you sign in. macOS may show the notice “Background Items Added”: that is it.
- **Portable version**: it has no service. Backups run as long as the program stays open, even just as an icon.
The state of the service is in **Settings**, where you can also turn it off.
![Service and closing the window](impostazioni 1000x760)
### Closing the window
The X closes the window but the program stays active. On Windows its icon is next to the clock, at the bottom right (if you do not see it press the ^ arrow); on Mac in the menu bar; on Linux in the panel, if your desktop shows icons there. One click opens the window again; with a right click you can run a backup or quit. If you prefer the X to really close the program, change it in Settings.
## 3. Checking your backups
![The Overview](- 1000x700 x=1)
The **Overview** tells you at once whether everything is fine. The small bars show the latest backups: light blue successful, yellow with warnings, red failed. **History** has the details of every operation.
If more than half of your files change all at once the program warns you: it could be a virus encrypting files. In that case it does not delete old backups for 30 days.
## 4. Restoring files
![Restoring single files](ripristino?archivio=E:%5CBackup%5COFFICE-PC%5CDocuments 1050x720)
1. Open **Restore** and choose the backup, or press **Open from disk** for a backup made on another computer.
2. Choose the date on the left.
3. Browse the folders or search a file by name, then tick what you need. If you tick nothing you restore everything.
4. Choose whether to put the files back in place or in another folder, and what to do if they already exist. “Keep both” is the safest choice.
5. Press **Restore**.
### One file from a disk backup
![One file from a backup of the entire computer](ripristino?archivio=E:%5CBackup%5CPC%5CComputer 1050x900 fermo=1&dentro=1)
1. In **Restore** choose the “Entire computer” or disk backup, and the date.
2. Click the name of the disk, then the partition, and open the folders as you would on the computer. On Windows your files are usually in Users, in the folder with your name. You can also search a file by name: the search starts from the open folder.
3. Tick files and folders, press **Restore** and choose where to put them.
It works with Windows disks (NTFS), Linux disks (ext4), USB sticks and external drives (FAT and exFAT), and from any computer. Encrypted partitions (BitLocker, LUKS) and other formats cannot be browsed: restore those as a whole. The few files that Windows encrypts or compacts in its own way, such as some system files, are left out: the program lists them in the warnings.
### Checking a backup
**Check integrity** reads the whole backup again and checks that it is not damaged.
## 5. Disaster recovery
![Disaster recovery](disaster 1000x1000)
### Emergency kit
It creates a folder with the ready-to-run program, the computer sheet (disks, network, installed programs) and the instructions. Put it on a USB stick and keep it away from the computer. The backup password is not in the kit: keep it separately.
### Copy of the whole computer
Press **Create a backup of the entire computer**: it is a backup like any other, so it can be scheduled, encrypted and made immutable. To restore it, start the computer from the ISO.
On Windows you also find, as an alternative, the image made with the Windows tool. It is restored from the Windows recovery environment: Troubleshoot, System Image Recovery.
On a **Mac** the system is reinstalled from macOS Recovery: hold the power button, or Command-R on Intel Macs. Then open the emergency kit and restore your files.
### Bootable ISO
It is a complete system with Universal Backup, which works even if the computer no longer starts. It needs a 64-bit Intel or AMD PC.
1. Write the ISO file to a USB stick of at least 2 GB with Rufus or balenaEtcher. The content of the stick is erased.
2. Turn on the computer and choose the USB stick from the boot menu (usually F12, F11, F9 or Esc).
3. Connect the backup drive: in the folder windows you find it on the left, under “Drives”. For a NAS use the “Network folder” button in the bottom bar.
4. **To save the whole computer**: new backup, “Entire computer”.
5. **To restore it**: Restore, Open from disk, choose the date, tick the disk or partition to restore and press **Erase and write here** next to the destination. With several disks repeat for each one. The destination must be at least as large as the original.
> Writing an image to a disk erases all its content. Check carefully which disk you choose.
## 6. Cloning a disk
**Clone disk** copies a whole disk to another one, including between two USB drives, without making a backup first. Use it to keep a spare disk ready to start, or to move to a new disk. It is not available on Mac.
![Cloning a disk](clona 1000x1310 fermo=1&clona=1)
1. Connect the disk where the copy will be created. On Windows open the program as administrator: you can clone the Windows disk while you use it. For the system disk of a Linux PC start the computer from the ISO.
2. Choose the disk to copy and the one where the copy is created. The second can be smaller, if the partitions fit; if it is larger the extra space stays free and you can assign it later with Disk Management.
3. Say how you will use the copy: connected to a USB port, or installed inside the computer in place of the current disk.
4. Press **Erase and clone**. At the end the copy is read back and compared with the original.
> The content of the disk where you create the copy is erased. Check its name and size before confirming.
### Starting the copy
Turn the computer on while pressing the boot menu key (often F12, F11, F9 or Esc) and choose the USB drive. The first start may be slower. An external SSD is better: the system is very slow from a USB stick.
- **Windows**: the copy gets its own identifiers, so the original can stay connected.
- **Linux, encrypted disks or formats the program does not know**: the identifiers stay the same. Disconnect the original before starting the copy.
- **BitLocker**: clone from the program opened in Windows; the copy will not be encrypted, and you can turn BitLocker on again afterwards. When cloning from the ISO the disk stays encrypted and may not start from USB.
Windows and some programs may ask for activation again, especially on another computer.
## 7. Email notifications
![Mail server settings](notifiche 1000x620)
Enter the SMTP server details of your mailbox and press **Send test email**: it saves them and sends a message. The most common values are port 587 with STARTTLS or 465 with SSL/TLS. Gmail and Outlook need an “app password”, created in the account security settings.
For each backup you choose whether to always get the email, only when there is a problem, or never.
## 8. Updates
The program checks for a new version and tells you at the top. Press **Update now**: it downloads the package, checks its signature, installs it and restarts. With .deb and .rpm packages the download page opens. You can also check from Settings.
## 9. Privacy and support
Your files are never sent to wolmuti. Every installation or update sends an anonymous message (version, system, language, configured country), which you can turn off in Settings.
For problems, opinions or ideas use **Support & feedback** in the program, or write to support@wolmuti.com. Website: wolmuti.com.
