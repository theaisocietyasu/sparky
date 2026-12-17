# Helpers for bench jobs: start the stubs and the engine on this node, wait for them, stop them.
PY=$B/python/cpython-3.12.16-linux-x86_64-gnu/bin/python3
BENCH=$B/repo/apps/bench
export SPARKY_ENGINE__SERVICE_TOKEN=bench-token-not-a-secret
engine_env() {  # $1 workdir, $2 model base url
  export SPARKY_CONFIG_FILE=$B/repo/sparky.toml
  export SPARKY_APP__ENV=bench SPARKY_APP__HTTP_ADDR=127.0.0.1:8080 SPARKY_APP__LOG_LEVEL=warn
  export SPARKY_MODEL__BASE_URL=$2 SPARKY_MODEL__API_KEY=none
  export SPARKY_PLATFORM__URL=http://127.0.0.1:8100 SPARKY_PLATFORM__TOKEN=bench-platform-token
  export SPARKY_DISCORD__GUILD_ID=0 SPARKY_MEMORY__KEY=$(head -c 32 /dev/urandom | base64)
  export SPARKY_STORE__PATH=$1/sparky.db SPARKY_TRACE__DIR=$1/traces SPARKY_TELEMETRY__PHOENIX_URL=
  # The corpus is the only knowledge, so tools that reach the web are off.
  export SPARKY_SANDBOX__ENABLED=false SPARKY_READ_PAGE__ENABLED=false SPARKY_PAPERS__ENABLED=false
  export SPARKY_WIKIPEDIA__ENABLED=false SPARKY_NUDGES__ENABLED=false SPARKY_CANVAS__ENABLED=false
}
wait_http() {  # $1 url, $2 seconds
  for _ in $(seq 1 $(( $2 * 20 ))); do curl -sf -o /dev/null "$1" && return 0; sleep 0.05; done
  echo "timeout waiting for $1" >&2; return 1
}
start_platform() {  # $1 query log
  $PY $BENCH/stubs/stub_platform.py 8100 $BENCH/corpus/pages.jsonl ${1:-} > $W/platform.log 2>&1 &
  PLAT_PID=$!; wait_http http://127.0.0.1:8100/health 30
}
start_engine() {  # cwd is $W so .sparky lands there
  (cd $W && exec $B/bin/engine) > $W/engine.log 2>&1 &
  ENGINE_PID=$!; wait_http http://127.0.0.1:8080/health/live 60 || { tail -20 $W/engine.log; return 1; }
}
stop_engine() { kill $ENGINE_PID 2>/dev/null; wait $ENGINE_PID 2>/dev/null; }
