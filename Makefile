# make && sudo make install
# For one user: make install PREFIX=$HOME/.local

PREFIX ?= /usr/local
DESTDIR ?=
BINDIR ?= $(PREFIX)/bin
DATADIR ?= $(PREFIX)/share

.PHONY: build check install uninstall

build:
	cargo build --release --locked

check:
	cargo test --locked

install: build
	install -Dm755 target/release/triveni "$(DESTDIR)$(BINDIR)/triveni"
	install -d "$(DESTDIR)$(DATADIR)/applications"
	sed 's#@bindir@#$(BINDIR)#' data/io.github.kyrenaios.Triveni.desktop.in > "$(DESTDIR)$(DATADIR)/applications/io.github.kyrenaios.Triveni.desktop"
	install -Dm644 data/triveni.svg "$(DESTDIR)$(DATADIR)/icons/hicolor/scalable/apps/triveni.svg"
	install -Dm644 -t "$(DESTDIR)$(DATADIR)/licenses/triveni" LICENSE licenses/third-party.txt

uninstall:
	rm -f "$(DESTDIR)$(BINDIR)/triveni"
	rm -f "$(DESTDIR)$(DATADIR)/applications/io.github.kyrenaios.Triveni.desktop"
	rm -f "$(DESTDIR)$(DATADIR)/icons/hicolor/scalable/apps/triveni.svg"
	rm -f "$(DESTDIR)$(DATADIR)/licenses/triveni/LICENSE" "$(DESTDIR)$(DATADIR)/licenses/triveni/third-party.txt"
