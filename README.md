# Translate

The SplashOS translator, written in Rust with GTK 4 and libadwaita. It
translates on the computer itself: nothing you type or show it is sent
anywhere, and it works without internet once a language is downloaded (20 to
60 MB, one time).

- **Text**, while you type, between about 50 languages; it finds out by itself
  which one it is.
- **Pictures**: open, drop or paste one, and the translation is painted over
  the text. *As Text* gives what was read.
- **The camera**: the button starts
  [Camera](https://github.com/MVDW-SplashOS/SplashCamera) in its Translate
  mode, which does the same live.

Text goes through English when neither side is English, so those translations
are a bit less good. Pictures in Hebrew, Bengali, Gujarati, Kannada, Malayalam
and Urdu cannot be read yet, and handwriting mostly not.

The work is done by `splash-translate` in
[SplashKit](https://github.com/MVDW-SplashOS/SplashKit), which runs

- the translation models of
  [Firefox Translations](https://github.com/mozilla/translations) (MPL-2.0),
  downloaded from Mozilla;
- the reading models of [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR)
  (Apache-2.0), downloaded from the
  [`reading-1`](https://github.com/MVDW-SplashOS/SplashTranslate/releases/tag/reading-1)
  release here.

| File | What |
|------|------|
| `src/gui.rs` | the window |
| `src/picture.rs` | the widget with a picture and its translations |

## Building

```sh
cargo build --release
```

Needs GTK 4.12+ and libadwaita 1.5+. On SplashOS that libadwaita is
[SplashAdwaita](https://github.com/MVDW-SplashOS/SplashAdwaita), a drop-in
replacement: the app gets the SplashOS look from it without any code of its
own. To see that look on another distribution, build against SplashShell's
`.devdeps` (see its README).

`packaging/` is the SplashBuilder recipe. `.github/workflows/package.yml`
publishes the source tarball with the vendored crates as
`v<version>`. For `configuration/upstream-sources.yml`:

```yaml
splash_translate:
  url: "https://github.com/MVDW-SplashOS/SplashTranslate/releases/download/v{VERSION}/splash_translate-{VERSION}.tar.xz"
  subdir: true
```

## Tests

```sh
cargo test --lib
env -u WAYLAND_DISPLAY GDK_BACKEND=x11 xvfb-run -a cargo test --test gui
```

The GUI test opens the real window; without unsetting `WAYLAND_DISPLAY` it
would open on your own desktop. `SPLASH_TRANSLATE_DATA=<dir>` makes it
translate too (`~/.local/share` after downloading Dutch and Japanese in the
app), `-- download` makes it download a language. `SPLASH_SHOTS=<dir>` saves
pictures of it.

## License

GPL-3.0-or-later.
