# Install

On Linux or macOS:

    curl -fsSL https://raw.githubusercontent.com/xentropic-dev/shall/main/install.sh | sh

This downloads the latest release for your machine, checks its checksum
and puts `shall` in `~/.local/bin`. Check it worked:

    shall --version

## Other ways to run the installer

    # a specific release
    curl -fsSL https://raw.githubusercontent.com/xentropic-dev/shall/main/install.sh | SHALL_VERSION=v0.1.1 sh

    # a different directory
    curl -fsSL https://raw.githubusercontent.com/xentropic-dev/shall/main/install.sh | SHALL_INSTALL_DIR=~/bin sh

    # for every user on the machine
    curl -fsSL https://raw.githubusercontent.com/xentropic-dev/shall/main/install.sh | sudo SHALL_INSTALL_DIR=/usr/local/bin sh

    # with wget instead of curl
    wget -qO- https://raw.githubusercontent.com/xentropic-dev/shall/main/install.sh | sh

To read the script before running it:

    curl -fsSL https://raw.githubusercontent.com/xentropic-dev/shall/main/install.sh -o install.sh
    less install.sh
    sh install.sh

## Update and uninstall

To update, run the installer again. To uninstall, delete the binary:

    rm ~/.local/bin/shall

## Build from source

Prebuilt binaries exist for Linux and macOS on x86-64 and ARM. Anywhere
else, or to build from source, with Rust installed:

    cargo install --git https://github.com/xentropic-dev/shall shall
