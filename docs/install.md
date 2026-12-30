# Installing a build that is not signed

The installers are not signed with a certificate that Windows or macOS know: that costs
money every year ([open-items.md](open-items.md), item 7). Each system therefore asks
once whether you mean it. These are the steps to give to someone who is not technical.

## Windows

1. Open the file that ends in `-setup.exe`.
2. A blue box says **Windows protected your PC**. Choose **More info**, then **Run anyway**.
3. The installer asks nothing else that matters. It installs for you only and needs no
   administrator.

If there is no **Run anyway**, or the box says the app was blocked by **Smart App
Control**, that computer refuses every unsigned program and nothing in the installer can
change it. Smart App Control can be switched off in Windows Security, under App & browser
control, but it cannot be switched on again without resetting Windows: do not ask
someone to do that for this.

## macOS (Apple Silicon: M1 and newer)

1. Open the `.dmg` and drag **Read Aloud** to **Applications**.
2. Open it. macOS says it cannot check it for malicious software. Choose **Done**.
3. Open **System Settings**, **Privacy & Security**, and scroll down to the line about
   Read Aloud. Choose **Open Anyway**, and confirm with your password or fingerprint.
4. From then on it opens like any other app.

Intel Macs are not supported.

## Linux

- **Debian, Ubuntu, Mint:** open the `.deb` with the software installer, or in a terminal
  in the folder it was saved to: `sudo apt install ./Read-Aloud_*_amd64.deb`
- **Anything else:** make the `.AppImage` executable (in the file's properties, or
  `chmod +x`) and run it. It is three times the size of the package because it carries
  its own copy of the web view.

## New versions

Read Aloud looks for a newer version once a day and says so at the foot of the library when it has
one ready. **Restart to update** puts it in place, and the library, the voices and the settings stay.

- **Windows:** a small window with a progress bar, and the app opens again. The blue box of the first
  time should not come back, since no browser fetched the file. On a computer with Smart App
  Control it would be refused, as the first one was.
- **macOS:** the app must be in **Applications**, not in the window it came in. It should open
  without another **Open Anyway**. macOS may ask once whether Read Aloud may change apps on this
  Mac, and again whether it may accept incoming connections: allow both.
- **Linux, AppImage:** the file itself is replaced and keeps its name, also if there is an older
  number in it.
- **Linux, `.deb`:** Read Aloud says that a new version is out, and **Get it** shows the page. Install
  the new `.deb` like the first one.

Windows and macOS have not been tried yet ([open-items.md](open-items.md), item 31).

## Listening on a phone

When **Listen on my phone** is turned on for the first time, the system may ask whether Read
Aloud may be reached by other devices. The phone cannot open the page without it.

- **Windows** asks "Do you want to allow public and private networks to access this app?":
  choose **Allow**. If the phone still finds nothing, look in Settings, Network & internet, under
  the Wi-Fi's properties: the network should be **Private**.
- **macOS** asks whether Read Aloud may accept incoming connections, if its firewall is on:
  choose **Allow**.
- **Linux** does not ask. Where a firewall is on, it has to let port 14350 in from the home
  network; with `ufw`: `sudo ufw allow from 192.168.0.0/16 to any port 14350 proto tcp`

A VPN on the computer or on the phone usually keeps the two apart: turn it off, or allow the
local network in its settings. Guest Wi-Fi often keeps devices apart too.

## First start

The app downloads its voices once (99 MB) and says how far it is. After that it needs no
internet, and nothing you give it to read leaves the computer ([privacy.md](privacy.md)).
