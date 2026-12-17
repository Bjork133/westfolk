# Сборка под Windows

Кросс-сборка с Arch Linux через `cargo-xwin`: MSVC-окружение скачивается
автоматически, Visual Studio на машине не нужен.

## Что поставить один раз

```bash
# rustup и таргет
rustup target add x86_64-pc-windows-msvc

# линковщик и SDK-заголовки
cargo install cargo-xwin --locked

# clang-cl нужен для сборки встроенного SQLite
sudo pacman -S clang
```

`cargo-xwin` кладёт SDK в `~/.cache/cargo-xwin`, при первой сборке качает
Windows SDK и CRT.

## Сборка

```bash
./scripts/build-windows.sh
```

Важно: сборка должна идти через rustup-тулчейн. Если `cargo` в PATH — системный
пакет, он не увидит Windows-таргет; скрипт сам добавляет `~/.cargo/bin` впереди
PATH, а при ручном запуске нужно то же самое:

```bash
PATH="$HOME/.cargo/bin:$PATH" cargo xwin build --release -p westfolk-app \
  --target x86_64-pc-windows-msvc
```

Бинарь: `target/x86_64-pc-windows-msvc/release/westfolk.exe`.

## Что нужно на самой Windows-машине

- `ffmpeg.exe` рядом с `westfolk.exe` — только для кнопки «Скачать mp4»;
  без него приложение работает, экспорт сообщит об ошибке в шторке.
- База мира создаётся в `%APPDATA%\westfolk\westfolk.db`. Перенести мир можно,
  скопировав этот файл; зерно и эпоха лежат внутри.
- Видеокарта с Direct3D 12 (wgpu выберет DX12 на Windows).

## Почему не mingw

MSVC-путь не требует отдельного кросс-компилятора C и точнее повторяет
окружение, в котором приложение будет запускаться. Если понадобится
`x86_64-pc-windows-gnu`, придётся ставить `mingw-w64-gcc` и собирать SQLite
через него — это отдельная ветка, в проекте не настроена.
