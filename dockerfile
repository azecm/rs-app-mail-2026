# ==========================================
# Этап 1: Базовый образ с cargo-chef, wasm32 и trunk
# ==========================================
FROM rust:1.99-slim-bookworm AS chef
WORKDIR /app

# Системные зависимости для сборки
RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config libssl-dev ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Добавляем таргет для WebAssembly, ставим cargo-chef и компилируем trunk
RUN rustup target add wasm32-unknown-unknown \
    && cargo install cargo-chef --locked \
    && cargo install trunk --locked

# ==========================================
# Этап 2: Подготовка рецепта зависимостей
# ==========================================
FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

# ==========================================
# Этап 3: Сборка зависимостей и всего проекта
# ==========================================
FROM chef AS builder
COPY --from=planner /app/recipe.json recipe.json

# Сначала компилируем только зависимости (слой закэшируется Docker'ом)
RUN cargo chef cook --release --recipe-path recipe.json \
    && cargo chef cook --release --target wasm32-unknown-unknown --package client-leptos --recipe-path recipe.json

# Копируем исходный код проекта
COPY . .


# Убеждаемся, что папка для csp.conf существует
RUN mkdir -p /app/client-leptos/static

# 1) Переходим в /app/builder (как при локальном запуске) и запускаем build.rs
RUN cd /app/builder && touch build.rs && cargo build

# 2) Собираем сервер на Axum
RUN cargo build --release --package server-axum

# ==========================================
# Этап 4: Минимальный Runtime-образ
# ==========================================
FROM debian:bookworm-slim AS runtime
WORKDIR /app

# Нужны только корневые сертификаты (для tls-rustls)
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Создаем непривилегированного пользователя
RUN useradd -m -u 1000 appuser

# Копируем скомпилированный бинарник сервера
COPY --from=builder /app/target/release/server-axum /app/server-axum

# Копируем собранную статику фронтенда из client-leptos/release
# ВНИМАНИЕ: проверьте значение FRONTEND_PATH в server-axum/src/constants.rs!
# Если там указано "./release" или "./dist", поправьте путь назначения (второй аргумент COPY)
COPY --from=builder /app/client-leptos/release /app/release
COPY --from=builder /app/client-leptos/static /app/static

RUN chown -R appuser:appuser /app
USER appuser

EXPOSE 3035

CMD ["/app/server-axum"]
