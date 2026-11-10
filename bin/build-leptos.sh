#cd client-leptos
#trunk build --release --dist release
#
cd builder
touch build.rs && cargo build -vv

../bin/sync_to_server.sh
