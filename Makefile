# make && sudo make install
# For one user: make install PREFIX=$HOME/.local

PREFIX ?= /usr/local
DESTDIR ?=
BINDIR ?= $(PREFIX)/bin
DATADIR ?= $(PREFIX)/share
# Not in share/triveni: for one user, that is where the library and the notes are
LIBDIR ?= $(PREFIX)/lib/triveni
# What the program needs beside itself. The shell expands these, for names of texts have ` and ' in them
SHARED = tools/*.py tools/vendor/pyewts/*.py tools/vendor/pyewts/LICENSE translations/glossary.json translations/*/SA_*.json \
	data/sources.tsv data/downloads.json translations/SA_*.json
# Not finished
NOT_YET = translations/SA_K05_bsu049_u.json

.PHONY: build check install uninstall

build:
	cargo build --release --locked

check:
	cargo test --locked
	python3 -B tools/ours.py --check

install: build
	install -Dm755 target/release/triveni "$(DESTDIR)$(BINDIR)/triveni"
	install -d "$(DESTDIR)$(DATADIR)/applications"
	sed 's#@bindir@#$(BINDIR)#' data/io.github.kyrenaios.Triveni.desktop.in > "$(DESTDIR)$(DATADIR)/applications/io.github.kyrenaios.Triveni.desktop"
	install -Dm644 data/triveni.svg "$(DESTDIR)$(DATADIR)/icons/hicolor/scalable/apps/triveni.svg"
	install -Dm644 -t "$(DESTDIR)$(DATADIR)/licenses/triveni" LICENSE licenses/third-party.txt
	for f in $(SHARED); do [ "$$f" = $(NOT_YET) ] || install -Dm644 "$$f" "$(DESTDIR)$(LIBDIR)/$$f" || exit 1; done

uninstall:
	rm -f "$(DESTDIR)$(BINDIR)/triveni"
	rm -f "$(DESTDIR)$(DATADIR)/applications/io.github.kyrenaios.Triveni.desktop"
	rm -f "$(DESTDIR)$(DATADIR)/icons/hicolor/scalable/apps/triveni.svg"
	rm -f "$(DESTDIR)$(DATADIR)/licenses/triveni/LICENSE" "$(DESTDIR)$(DATADIR)/licenses/triveni/third-party.txt"
	for f in $(SHARED); do unlink "$(DESTDIR)$(LIBDIR)/$$f" 2>/dev/null || true; done
