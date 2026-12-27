# Install Kur Desktop

[Download Kur from GitHub Releases](https://github.com/Beka-sketch/kur/releases/latest). Expand **Assets** and pick one file for your computer. The source archives are for developers. You do not need Git, Rust, a terminal or an AI subscription for the included templates.

## Windows · Intel or AMD 64-bit

1. Open **Kur-Windows-x64-Setup.exe** in Downloads.
2. Follow the installer. Allow time for WebView2 setup if Windows needs it. This step may require internet access.
3. Open **Kur** from Start.

## macOS · Apple silicon and Intel

1. Open **Kur-macOS-Universal.dmg** in Finder.
2. Drag **Kur** to **Applications**. Eject the disk image.
3. Open **Kur** from Applications.

## Linux · x86-64

| System | File | How to open |
| --- | --- | --- |
| Ubuntu or Debian | **Kur-Linux-amd64.deb** | Open with the graphical software installer, then choose Install. |
| Fedora | **Kur-Linux-x86_64.rpm** | Open with Software, then choose Install. |
| Other compatible desktops | **Kur-Linux-x86_64.AppImage** | Save it in a permanent folder. In file properties, allow execution as a program, then double-click. |

The DEB and RPM packages install a launcher. Some desktops need an additional graphical package installer or native WebKit libraries. If AppImage support is missing, try the native package for your distribution.

## Before opening

This community release has no Windows publisher certificate or Apple notarization. Windows or macOS may warn or block launch. Use only the linked release from Beka-sketch. If your device requires approved software, check with its administrator. Do not turn off system protections.

## First run

1. Under **or start from a shared config**, select **Team Tasks**. The **Design it** button is for the optional AI helper.
2. Choose **+ Task**, type **Prepare a trial lesson**, choose **Doing**, and save.
3. Close and reopen Kur. The card should still be under **Doing**.

The other starter apps are **Appointments**, **Shop Inventory** and **Visa Agency**. The launcher reopens one project per user. Choose a template carefully. To try another, quit Kur completely, back up the whole project folder and rename the original folder before opening Kur again. To return, quit Kur, move the new project aside and restore the original folder name.

## Find your data

- **Windows** — paste `%USERPROFILE%\Kur\my-app` into File Explorer’s address bar.
- **macOS** — in Finder choose **Go → Go to Folder** and enter `~/Kur/my-app`.
- **Linux** — open **Home → Kur → my-app**.

Close Kur before copying the entire folder. Include the hidden `.kur` directory, which holds records and snapshots. The visible `app.toml` describes the design. Back up the project before upgrading or uninstalling.

For help, [report the step where you got stuck](https://github.com/Beka-sketch/kur/issues/new?template=first-run.md). Include the operating system, package name and error text. Remove personal details and leave out the database and provider settings.
