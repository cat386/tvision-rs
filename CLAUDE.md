# tvision-rs: правила для работы с кодом

Порт Turbo Vision на Rust. Рабочее пространство: библиотека (корень),
дизайнер форм `tools/tvcreator`, редактор тем `tools/tvtheme`. Устройство
исходников — `docs/19-sources.md`.

## Общее

* Без внешних зависимостей; минимальная версия Rust — 1.90.
* Документация, комментарии и примеры — на русском.
* Публичный API не меняется без явной просьбы.

## Проверки перед коммитом

```text
cargo fmt --all -- --check
cargo test --workspace --all-targets
cargo test --all-targets --features sqlite
cargo clippy --all-targets --workspace --features sqlite -- -D warnings
cargo +1.90 check --workspace --all-targets --features sqlite
```

## Новый виджет — сразу и в TVCreator

Добавили публичный виджет в `src/widgets` — в том же PR добавьте его в
дизайнер форм по чек-листу «Как добавить виджет» из
`tools/tvcreator/README.md`: модель и файл `.tvui`, холст (`build.rs`),
генерация кода (`codegen.rs`), свойства (`props.rs`), пример в
`tools/tvcreator/forms/widgets.tvui` с перегенерированным
`examples/forms/widgets.rs`, таблицы в README.

Не подходит для форм (часть программы или окна, готовый диалог,
контейнер со страницами) — напишите в PR, почему.
