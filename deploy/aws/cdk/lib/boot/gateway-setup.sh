#!/bin/bash
set -euo pipefail
# shellcheck source=/dev/null
. /etc/nessa/stack.env

CADDY_VERSION=2.10.2
CADDY_SHA512=747df7ee74de188485157a383633a1a963fd9233b71fbb4a69ddcbcc589ce4e2cc82dacf5dbbe136cb51d17e14c59daeb5d9bc92487610b0f3b93680b2646546
GATEWAY_PORT=7420
CADDYFILE=/etc/caddy/Caddyfile

fetch() {
  curl --fail --location --silent --show-error --retry 8 --retry-all-errors --output "$2" "$1"
}

sandbox_settings() {
  if [ -z "$NESSA_SANDBOX_IMAGE" ]; then
    return 0
  fi
  case "$NESSA_SANDBOX_COMPUTE" in
    ec2 | boat) ;;
    *) return 1 ;;
  esac
  echo "NESSA_SANDBOX_PROVIDER=$NESSA_SANDBOX_COMPUTE"
  if [ "$NESSA_SANDBOX_COMPUTE" = ec2 ]; then
    cat <<SANDBOXES
NESSA_EC2_REGION=$NESSA_AWS_REGION
NESSA_EC2_LAUNCH_TEMPLATE=$NESSA_SANDBOX_LAUNCH_TEMPLATE
NESSA_EC2_LAUNCH_TEMPLATE_VERSION=$NESSA_SANDBOX_LAUNCH_TEMPLATE_VERSION
NESSA_EC2_SUBNETS=$NESSA_SANDBOX_SUBNETS
NESSA_EC2_INSTANCE_TYPES=$NESSA_SANDBOX_INSTANCE_TYPES
SANDBOXES
  fi
  echo "NESSA_SANDBOX_IMAGE=$NESSA_SANDBOX_IMAGE"
}

identity_settings() {
  cat <<IDENTITY
NESSA_IDENTITY_PROVIDER=$NESSA_IDENTITY_PROVIDER
NESSA_IDENTITY_ISSUER=$NESSA_IDENTITY_ISSUER
NESSA_IDENTITY_CLIENT_ID=$NESSA_IDENTITY_CLIENT_ID
IDENTITY
  case "$NESSA_IDENTITY_PROVIDER" in
    cognito)
      echo "NESSA_IDENTITY_USER_POOL_ID=$NESSA_IDENTITY_USER_POOL_ID"
      echo "NESSA_IDENTITY_ADMIN_ROLE=$NESSA_IDENTITY_ADMIN_ROLE"
      ;;
    oidc)
      echo "NESSA_IDENTITY_MEMBERS=roster"
      echo "NESSA_IDENTITY_FIRST_ADMIN=$NESSA_ADMIN_EMAIL"
      ;;
    *) return 1 ;;
  esac
}

enterprise_settings() {
  cat <<ENTERPRISE
NESSA_PORT=7421
NESSA_DEPLOYMENT_ID=$NESSA_DEPLOYMENT_ID-enterprise
NESSA_DATA_DIR=/var/lib/nessa/enterprise/data
NESSA_WORKLOAD_IDENTITY_DIR=/var/lib/nessa/enterprise/identity
NESSA_ENTERPRISE_LISTEN=0.0.0.0:$NESSA_ENTERPRISE_PORT
NESSA_ENTERPRISE_PUBLIC_ORIGIN=https://$NESSA_GATEWAY_ADDRESS:$NESSA_ENTERPRISE_PORT
ENTERPRISE
}

runs_release() {
  local pid
  pid=$(systemctl show --property MainPID --value "$1")
  [ "${pid:-0}" != 0 ] || return 1
  [ "$(readlink -f "/proc/$pid/exe")" = "/opt/nessa/$NESSA_VERSION/nessa" ]
}

serves_release() {
  runs_release nessa-gateway.service || return 1
  curl --fail --silent --output /dev/null --max-time 5 "http://127.0.0.1:$GATEWAY_PORT/health"
}

enterprise_serves_release() {
  runs_release nessa-enterprise.service || return 1
  timeout 5 bash -c ": < /dev/tcp/127.0.0.1/$NESSA_ENTERPRISE_PORT" 2>/dev/null
}

write_front() {
  cat > "$CADDYFILE" <<CADDY
{
  email $NESSA_ADMIN_EMAIL
}
$NESSA_GATEWAY_ADDRESS {
  $1
  reverse_proxy 127.0.0.1:$GATEWAY_PORT
}
CADDY
  systemctl restart caddy.service
}

switch_front() {
  local asked=0
  systemctl restart nessa-gateway.service || true
  until serves_release; do
    asked=$((asked + 1))
    [ "$asked" -lt 120 ] || return 1
    sleep 5
  done
  if [ -n "$NESSA_ENTERPRISE_NAME" ] && ! enterprise_serves_release; then
    write_front ""
    echo "waiting for the enterprise server; journalctl -u nessa-enterprise says why it does not start"
    until enterprise_serves_release; do sleep 5; done
  fi
  write_front "header /health X-Nessa-Release \"$NESSA_VERSION\""
}

id -u nessa >/dev/null 2>&1 || useradd --system --home-dir /var/lib/nessa --create-home --shell /sbin/nologin nessa
id -u caddy >/dev/null 2>&1 || useradd --system --home-dir /var/lib/caddy --create-home --shell /sbin/nologin caddy
install -d -m 0755 /opt/nessa /etc/caddy
install -d -m 0700 -o nessa -g nessa /var/lib/nessa/data /var/lib/nessa/workload

if [ "$(/usr/local/bin/caddy version 2>/dev/null | cut -d' ' -f1)" != "v$CADDY_VERSION" ]; then
  work=$(mktemp -d)
  fetch "https://github.com/caddyserver/caddy/releases/download/v$CADDY_VERSION/caddy_${CADDY_VERSION}_linux_amd64.tar.gz" "$work/caddy.tar.gz"
  echo "$CADDY_SHA512  $work/caddy.tar.gz" | sha512sum --check --status
  tar --extract --gzip --file "$work/caddy.tar.gz" --directory "$work" caddy
  install -m 0755 "$work/caddy" /usr/local/bin/caddy
  setcap cap_net_bind_service=+ep /usr/local/bin/caddy
  rm -rf "$work"
fi

if [ ! -s /var/lib/nessa/workload/cert.pem ]; then
  openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 3650 \
    -subj "/CN=$NESSA_DEPLOYMENT_ID.replicas.nessa.internal" \
    -addext "subjectAltName=DNS:$NESSA_DEPLOYMENT_ID.replicas.nessa.internal" \
    -keyout /var/lib/nessa/workload/key.pem -out /var/lib/nessa/workload/cert.pem
  cp /var/lib/nessa/workload/cert.pem /var/lib/nessa/workload/ca.pem
  chown nessa:nessa /var/lib/nessa/workload/*.pem
  chmod 0600 /var/lib/nessa/workload/key.pem
fi

cat > /etc/nessa/gateway.env <<ENVIRONMENT
NESSA_STAGE=prod
NESSA_HOST=127.0.0.1
NESSA_PORT=$GATEWAY_PORT
NESSA_DATA_DIR=/var/lib/nessa/data
NESSA_PUBLIC_ORIGIN=https://$NESSA_GATEWAY_ADDRESS
NESSA_DEPLOYMENT_ID=$NESSA_DEPLOYMENT_ID
NESSA_CELL_ID=$NESSA_CELL_ID
NESSA_REPLICA_SLOT=a
NESSA_WORKLOAD_IDENTITY_DIR=/var/lib/nessa/workload
NESSA_KMS_REGION=$NESSA_AWS_REGION
NESSA_KMS_KEY_ID=$NESSA_ORGANIZATION_KEY_ARN
NESSA_CELL_KMS_KEY_ID=$NESSA_CELL_KEY_ARN
NESSA_BLOB_REGION=$NESSA_AWS_REGION
NESSA_BLOB_BUCKET=$NESSA_BLOB_BUCKET
NESSA_BLOB_PREFIX=d_$NESSA_DEPLOYMENT_ID/
NESSA_ARTIFACT_REGION=${NESSA_ARTIFACT_REGION:-$NESSA_AWS_REGION}
NESSA_ARTIFACT_BUCKET=${NESSA_ARTIFACT_BUCKET:-$NESSA_BLOB_BUCKET}
NESSA_ARTIFACT_PREFIX=${NESSA_ARTIFACT_PREFIX:-d_$NESSA_DEPLOYMENT_ID/artifacts}
NESSA_RUNNER_URL=https://$NESSA_GATEWAY_ADDRESS
ENVIRONMENT
identity_settings >> /etc/nessa/gateway.env
if [ -n "$NESSA_ENTERPRISE_NAME" ]; then
  echo "NESSA_ENTERPRISE_INVITE_FILE=/var/lib/nessa/enterprise/invite" >> /etc/nessa/gateway.env
fi
sandbox_settings >> /etc/nessa/gateway.env
chmod 0644 /etc/nessa/gateway.env

cat > /opt/nessa/database-env <<'SCRIPT'
#!/bin/bash
set -euo pipefail
# shellcheck source=/dev/null
. /etc/nessa/stack.env
secret=$(aws secretsmanager get-secret-value --region "$NESSA_AWS_REGION" --secret-id "$NESSA_DATABASE_SECRET_ARN" --query SecretString --output text)
url=$(SECRET="$secret" ENDPOINT="$NESSA_DATABASE_ENDPOINT" python3 -c '
import json, os, urllib.parse
secret = json.loads(os.environ["SECRET"])
quote = lambda value: urllib.parse.quote(value, safe="")
print("postgres://%s:%s@%s/nessa?sslmode=require" % (quote(secret["username"]), quote(secret["password"]), os.environ["ENDPOINT"]))
')
umask 077
printf 'NESSA_DEPLOYMENT_DATABASE_URL=%s\n' "$url" > "$RUNTIME_DIRECTORY/database.env"
SCRIPT
chmod 0755 /opt/nessa/database-env

cat > /opt/nessa/sandbox-root <<'SCRIPT'
#!/bin/bash
set -euo pipefail
[ -n "${NESSA_SANDBOX_PROVIDER:-}" ] || exit 0
umask 077
dir=$(mktemp -d "${RUNTIME_DIRECTORY:-/run/nessa}/sandbox-root.XXXXXX")
trap 'rm -rf "$dir"' EXIT
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 3650 \
  -keyout "$dir/root.key" -out "$dir/root.pem" -subj "/CN=Nessa sandbox root" \
  -addext "basicConstraints=critical,CA:TRUE,pathlen:0" \
  -addext "keyUsage=critical,keyCertSign,cRLSign"
tries=0
until /opt/nessa/current/nessa deployment import-sandbox-ca --cert "$dir/root.pem" --key "$dir/root.key" --if-absent; do
  tries=$((tries + 1))
  [ "$tries" -lt 6 ] || exit 1
  sleep 5
done
SCRIPT
chmod 0755 /opt/nessa/sandbox-root

cat > /etc/systemd/system/nessa-gateway.service <<'UNIT'
[Unit]
Description=Nessa team gateway
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=nessa
Group=nessa
RuntimeDirectory=nessa
RuntimeDirectoryMode=0700
EnvironmentFile=/etc/nessa/gateway.env
EnvironmentFile=-/run/nessa/database.env
ExecStartPre=/opt/nessa/database-env
ExecStartPre=/opt/nessa/current/nessa deployment check
ExecStartPre=/opt/nessa/sandbox-root
ExecStart=/opt/nessa/current/nessa server --runtime /opt/nessa/current
Restart=always
RestartSec=5s
TimeoutStopSec=30s
NoNewPrivileges=true
ProtectSystem=strict
ReadWritePaths=/var/lib/nessa
PrivateTmp=true

[Install]
WantedBy=multi-user.target
UNIT

cat > /etc/systemd/system/caddy.service <<'UNIT'
[Unit]
Description=Caddy, the TLS front of the Nessa gateway
After=network-online.target
Wants=network-online.target

[Service]
Type=notify
User=caddy
Group=caddy
Environment=XDG_DATA_HOME=/var/lib/caddy XDG_CONFIG_HOME=/var/lib/caddy
ExecStart=/usr/local/bin/caddy run --environ --config /etc/caddy/Caddyfile
ExecReload=/usr/local/bin/caddy reload --config /etc/caddy/Caddyfile --force
Restart=always
RestartSec=5s
LimitNOFILE=1048576
AmbientCapabilities=CAP_NET_BIND_SERVICE
NoNewPrivileges=true
ProtectSystem=strict
ReadWritePaths=/var/lib/caddy
PrivateTmp=true

[Install]
WantedBy=multi-user.target
UNIT

if [ -n "$NESSA_ENTERPRISE_NAME" ]; then
  install -d -m 0700 -o nessa -g nessa /var/lib/nessa/enterprise /var/lib/nessa/enterprise/data /var/lib/nessa/enterprise/identity
  enterprise_settings > /etc/nessa/enterprise.env
  chmod 0644 /etc/nessa/enterprise.env
  printf '%s' "$NESSA_ENTERPRISE_NAME" > /etc/nessa/enterprise-name
fi

cat > /opt/nessa/enterprise-identity <<'SCRIPT'
#!/bin/bash
set -euo pipefail
# shellcheck source=/dev/null
. /etc/nessa/stack.env
umask 077
secret() { aws secretsmanager "$@" --region "$NESSA_AWS_REGION" --secret-id "$NESSA_ENTERPRISE_IDENTITY_SECRET_ARN" --output text; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
if ! secret get-secret-value --query SecretString > kept 2> refused; then
  grep -q ResourceNotFoundException refused || { cat refused >&2; exit 1; }
  openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 3650 \
    -subj "/CN=Nessa enterprise root" \
    -addext "basicConstraints=critical,CA:TRUE,pathlen:0" \
    -addext "keyUsage=critical,keyCertSign,cRLSign" \
    -keyout root.key -out ca.pem
  openssl req -new -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes \
    -subj "/CN=Nessa enterprise" -keyout key.pem -out leaf.csr
  printf 'subjectAltName=DNS:%s,DNS:%s.replicas.nessa.internal\nbasicConstraints=critical,CA:FALSE\nextendedKeyUsage=serverAuth,clientAuth\n' \
    "$NESSA_GATEWAY_ADDRESS" "$NESSA_DEPLOYMENT_ID-enterprise" > leaf.ext
  openssl x509 -req -in leaf.csr -CA ca.pem -CAkey root.key -CAcreateserial -days 3650 -extfile leaf.ext -out leaf.pem
  cat leaf.pem ca.pem > cert.pem
  tar -czf - ca.pem cert.pem key.pem | base64 -w0 > kept
  secret put-secret-value --secret-string "file://$work/kept" > put
fi
base64 -d kept | tar -xzf - -C /var/lib/nessa/enterprise/identity
SCRIPT
chmod 0755 /opt/nessa/enterprise-identity

cat > /opt/nessa/enterprise-found <<'SCRIPT'
#!/bin/bash
set -euo pipefail
invite=/var/lib/nessa/enterprise/invite
if [ -e "$invite" ] && { [ ! -s "$invite" ] || [ -z "$(find "$invite" -mtime +364)" ]; }; then exit 0; fi
umask 077
year=31536000
address=${NESSA_PUBLIC_ORIGIN#https://}
made=$(mktemp "$invite.XXXXXX")
trap 'rm -f "$made"' EXIT
/opt/nessa/current/nessa enterprise found --if-absent --id "$NESSA_DEPLOYMENT_ID" --name "$(cat /etc/nessa/enterprise-name)" \
  --issuer "$NESSA_IDENTITY_ISSUER" --client "$NESSA_IDENTITY_CLIENT_ID" --membership roster \
  --first-organization-name "${address:0:64}" --invite-ttl-secs "$year" \
  | python3 -c 'import json, sys; sys.stdout.write(json.load(sys.stdin)["invite"]["token"])' > "$made"
mv "$made" "$invite"
SCRIPT
chmod 0755 /opt/nessa/enterprise-found

cat > /etc/systemd/system/nessa-enterprise.service <<'UNIT'
[Unit]
Description=Nessa enterprise server
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=nessa
Group=nessa
RuntimeDirectory=nessa-enterprise
RuntimeDirectoryMode=0700
EnvironmentFile=/etc/nessa/gateway.env
EnvironmentFile=/etc/nessa/enterprise.env
EnvironmentFile=-/run/nessa-enterprise/database.env
ExecStartPre=/opt/nessa/database-env
ExecStartPre=/opt/nessa/enterprise-identity
ExecStartPre=/opt/nessa/current/nessa deployment check
ExecStartPre=/opt/nessa/enterprise-found
ExecStart=/opt/nessa/current/nessa enterprise serve
KillSignal=SIGINT
Restart=always
RestartSec=5s
TimeoutStopSec=30s
NoNewPrivileges=true
ProtectSystem=strict
ReadWritePaths=/var/lib/nessa/enterprise
PrivateTmp=true

[Install]
WantedBy=multi-user.target
UNIT

systemctl daemon-reload
if [ -n "$NESSA_ENTERPRISE_NAME" ]; then
  systemctl enable nessa-enterprise.service
  systemctl restart --no-block nessa-enterprise.service
else
  systemctl disable --now nessa-enterprise.service
fi
systemctl enable caddy.service nessa-gateway.service
switch_front
