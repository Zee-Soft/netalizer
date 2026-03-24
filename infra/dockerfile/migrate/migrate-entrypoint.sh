#!/bin/sh
set -euo pipefail

# Build visible DSN for logs (mask password)
print_visible() {
  echo "postgres://$(echo -n "$DB_USER" | jq -s -R -r @uri):************@$(echo -n "$DB_HOST" | jq -s -R -r @uri):$(echo -n "$DB_PORT" | jq -s -R -r @uri)/$(echo -n "$DB_NAME" | jq -s -R -r @uri)?sslmode=$(echo -n "$DB_SSL_MODE" | jq -s -R -r @uri)"
}

create_db_if_missing_uri() {
  uri="$1"
  db_name=$(echo "$uri" | sed -n 's#.*://[^/]*/\([^?]*\).*#\1#p')
  
  # Extract user and password from URI
  db_user=$(echo "$uri" | sed -n 's#.*://\([^:]*\):.*#\1#p')
  db_pwd=$(echo "$uri" | sed -n 's#.*://[^:]*:\([^@]*\)@.*#\1#p')
  
  # Build master_uri by replacing database name with 'postgres' but keeping the same credentials
  master_uri=$(echo "$uri" | sed "s#/$db_name#/postgres#")
  
  echo "Ensuring database '$db_name' exists..."
  if ! PGPASSWORD="$db_pwd" psql "$master_uri" -U "$db_user" -tAc "SELECT 1 FROM pg_database WHERE datname='$db_name'" | grep -q 1; then
    echo "Creating database '$db_name'..."
    PGPASSWORD="$db_pwd" psql "$master_uri" -U "$db_user" -v ON_ERROR_STOP=1 -c "CREATE DATABASE \"$db_name\""
  fi
}

create_clickhouse_db_if_missing_uri() {
  uri="$1"
  # URI format: clickhouse://user:password@host:port/dbname?params
  
  # Remove scheme
  no_scheme=$(echo "$uri" | sed 's#^clickhouse://##')
  
  # Extract user:pass
  user_pass=$(echo "$no_scheme" | cut -d@ -f1)
  user=$(echo "$user_pass" | cut -d: -f1)
  pass=$(echo "$user_pass" | cut -d: -f2)
  
  # Extract host:port/dbname
  host_part=$(echo "$no_scheme" | cut -d@ -f2)
  
  # Extract dbname (remove query params first)
  path_query=$(echo "$host_part" | cut -d/ -f2-)
  db_name=$(echo "$path_query" | cut -d? -f1)
  
  # Extract host and port
  host_port=$(echo "$host_part" | cut -d/ -f1)
  host=$(echo "$host_port" | cut -d: -f1)
  # Native port is usually 9000. We need HTTP port 8123.
  # We'll assume 8123 if not specified in a separate env var.
  http_port="${CLICKHOUSE_HTTP_PORT:-8123}"
  
  echo "Ensuring ClickHouse database '$db_name' exists at $host:$http_port..."
  
  # Check if DB exists
  if ! curl -s -u "$user:$pass" "http://$host:$http_port/?query=SELECT+1+FROM+system.databases+WHERE+name='$db_name'" | grep -q 1; then
    echo "Creating ClickHouse database '$db_name'..."
    curl -s -u "$user:$pass" -X POST "http://$host:$http_port/" -d "CREATE DATABASE IF NOT EXISTS \"$db_name\""
  else
    echo "Database '$db_name' already exists."
  fi
}

create_db_if_missing_env() {
  echo "Ensuring database '$DB_NAME' exists..."
  master_dsn="postgres://$(echo -n "$DB_USER" | jq -s -R -r @uri):$(echo -n "$DB_PASSWORD" | jq -s -R -r @uri)@$(echo -n "$DB_HOST" | jq -s -R -r @uri):$(echo -n "$DB_PORT" | jq -s -R -r @uri)/postgres?sslmode=$(echo -n "$DB_SSL_MODE" | jq -s -R -r @uri)"
  if ! PGPASSWORD="$DB_PASSWORD" psql "$master_dsn" -tAc "SELECT 1 FROM pg_database WHERE datname='$DB_NAME'" | grep -q 1; then
    echo "Creating database '$DB_NAME'..."
    PGPASSWORD="$DB_PASSWORD" psql "$master_dsn" -v ON_ERROR_STOP=1 -c "CREATE DATABASE \"$DB_NAME\""
  fi
}

if [ -n "${DB_URI:-}" ] || [ -n "${DB_URL:-}" ]; then
  # Use DB_URI if set, otherwise fall back to DB_URL
  DATABASE_URI="${DB_URI:-${DB_URL}}"
  echo "Using database connection string:"
  masked=$(echo "$DATABASE_URI" | sed -E 's#(://[^:]+:)[^@]+#\1************#')
  echo "$masked"
  
  # Check if URI starts with postgres
  if echo "$DATABASE_URI" | grep -q "^postgres"; then
    if [ "${DB_CREATE_IF_MISSING:-true}" = "true" ]; then
      create_db_if_missing_uri "$DATABASE_URI"
    fi
  elif echo "$DATABASE_URI" | grep -q "^clickhouse"; then
    if [ "${DB_CREATE_IF_MISSING:-true}" = "true" ]; then
      create_clickhouse_db_if_missing_uri "$DATABASE_URI"
    fi
  fi
  
  migrate -path=/migrations -database "$DATABASE_URI" up
else
  visible=$(print_visible)
  echo "$visible"
  if [ "${DB_CREATE_IF_MISSING:-true}" = "true" ]; then
    create_db_if_missing_env
  fi
  migrate -path=/migrations -database "postgres://$(echo -n "$DB_USER" | jq -s -R -r @uri):$(echo -n "$DB_PASSWORD" | jq -s -R -r @uri)@$(echo -n "$DB_HOST" | jq -s -R -r @uri):$(echo -n "$DB_PORT" | jq -s -R -r @uri)/$(echo -n "$DB_NAME" | jq -s -R -r @uri)?sslmode=$(echo -n "$DB_SSL_MODE" | jq -s -R -r @uri)" up
fi
