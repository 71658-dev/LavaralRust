# Rust CMS

A content management system built on [Laravel for Rust](https://laravel.com/rust/docs) (`laravel-rust` 0.1) and PostgreSQL. Admins define their own content types and fields, writers fill them in, and the public site renders published entries in English and Traditional Chinese.

Pages are rendered on the server with MiniJinja templates and styled with Tailwind CSS v4 (the "Oxide" design). The only client-side script is a small plain-JavaScript file for the admin area.

## Features

- **Custom content types:** admins define content types made of fields. There are 12 field types: text, textarea, rich text (Markdown), number, boolean, date, datetime, email, URL, select, media and relation. Values are stored as PostgreSQL `JSONB` and validated against the content type's fields on every save.
- **Roles and permissions:**

  | Role | Can do |
  |---|---|
  | Admin | Everything, including managing content types and users |
  | Editor | Edit, publish and delete any entry; delete any media |
  | Author | Write entries; edit and delete their own drafts; delete their own uploads |

  Only admins and editors can publish. Deactivated accounts are signed out on their next request.
- **Two languages:** public pages are served in English at `/` and Traditional Chinese at `/zh-TW/`. Translations of the same entry are linked to each other. Interface text is in `lang/en.json` and `lang/zh-TW.json`.
- **Media library:** a file browser with Icons, List, Columns and Gallery views. A sidebar filters by Library (all, recent) or kind (images, videos, audio, other files), and the library can be searched and sorted. An info panel shows the selected file's details, with buttons to view or play it, copy its URL or delete it. Upload up to 10 files at once, at most 20 MB each. Images, documents, spreadsheets, slides, archives, audio and video are accepted. Files are checked by their contents, not their extension, and formats a browser could run on the site (HTML, SVG) are refused.
- **Markdown editor:** rich text fields have a formatting toolbar (bold, italic, heading, link, list, code) with Ctrl/⌘+B, I and K shortcuts. A Preview tab renders the text on the server with the same sanitiser as the public page. **Insert file** picks a file from the media library or uploads a new one: images are embedded, other files become links. Files dropped or pasted into the text are uploaded and inserted too.
- **Accounts:** sign in, password reset by email, change your password, and sign out your other devices.
- **Security:**
  - Content Security Policy with a per-request nonce
  - Rate limits on sign-in, password reset and uploads
  - No browser caching of admin and sign-in pages
  - An audit log of sign-ins, content changes, uploads and user changes, with IP addresses

## Requirements

- Rust 1.99 or newer
- Node.js 22.18+, 24.11+ or 26+
- PostgreSQL. Development and CI use version 18.

## Getting started

```bash
# 1. Create a database and a user for it
sudo -u postgres createuser --pwprompt cms
sudo -u postgres createdb --owner cms cms

# 2. Configure the app, then set DATABASE_URL in .env
cp .env.example .env

# 3. Install and build the frontend assets
npm install
npm run build

# 4. Create the tables and add a demo "Article" content type with two entries
cargo run -- migrate
cargo run -- db:seed

# 5. Create your first admin account (it asks for name, email and password)
cargo run -- cms:create-admin

# 6. Start the app server, queue worker and Vite together
npm run dev
```

The site is served at <http://localhost:8000>, and the admin area is at <http://localhost:8000/admin>. If the `laravel` CLI is installed, `laravel <command>` can replace `cargo run -- <command>`.

Outgoing mail is written to the log by default (`MAIL_MAILER=log`), so password-reset links show up in the server output. Set a real mailer in `.env` before going live.

## Development

| Task | Command |
|---|---|
| Run the tests | `cargo test` (filter by name: `cargo test uploads`) |
| Lint Rust | `cargo clippy --all-targets -- -D warnings` |
| Format Rust | `cargo fmt` |
| Lint and format the frontend | `npm run check` / `npm run check:fix` |
| Build the frontend assets | `npm run build` |
| List routes | `cargo run -- route:list` |

The tests need a PostgreSQL database reachable at `DATABASE_URL`. CI (`.github/workflows/ci.yml`) runs the checks above on every push to `main` and on every pull request.

Design tokens come from `design/tokens.css`. When that file is present, the Vite plugin in `vite/design-tokens.ts` copies the tokens into `resources/css/tokens.css`. Without it, the copy already in `resources/css/tokens.css` is used.

## Project layout

```
src/
  app.rs                 Application setup: migrations, auth, routing, middleware
  routes/web.rs          Every route, public and admin
  http/handlers/         Request handlers; admin/ holds the admin area
  http/middleware/       Locale, active-account, role and security-header middleware
  models/                User, ContentType, Entry, Media, AuditLog, with their policies and factories
  support/               Field validation, Markdown rendering, locales
  console/               The cms:create-admin command
database/
  migrations/            Schema migrations
  seeders/               Demo content
resources/
  views/                 MiniJinja templates (layouts, components, admin, site, auth, errors)
  css/  js/              Tailwind styles and the admin script
lang/                    UI translations (en, zh-TW)
tests/                   Feature tests
```

## Deployment

The app is one Rust binary that needs PostgreSQL and somewhere to store uploaded files on disk. It can't run on static hosts such as GitHub Pages. A VPS, or a container platform with a managed PostgreSQL database and a persistent volume, works.

### Build

```bash
npm run build                 # writes public/build/
cargo build --release         # writes target/release/cms
```

Copy the binary to the server along with `public/`, `resources/views/`, `lang/` and `storage/`, and start it from that directory. For example, put them all in `/srv/cms`.

### Configure

Set these in the server's `.env` (keep it readable only by the service user):

```ini
APP_ENV=production
APP_DEBUG=false
APP_KEY=base64:...            # a new key: ./cms key:generate --show
APP_URL=https://cms.example.com
SERVER_HOST=127.0.0.1         # only nginx connects to the app
SERVER_PORT=8000
DATABASE_URL=postgres://...
MAIL_MAILER=...               # a real mailer, for password resets
```

Run the migrations on every deploy, before the new version starts:

```bash
./cms migrate --force
```

### Run it with systemd

`/etc/systemd/system/cms.service`:

```ini
[Unit]
Description=Rust CMS
After=network.target postgresql.service

[Service]
WorkingDirectory=/srv/cms
ExecStart=/srv/cms/cms
User=www-data
Restart=always
TimeoutStopSec=30

[Install]
WantedBy=multi-user.target
```

Run a queue worker the same way, with `ExecStart=/srv/cms/cms queue:work`. The `www-data` user needs write access to `storage/`.

```bash
sudo systemctl enable --now cms
```

### Put nginx in front

nginx terminates HTTPS, serves the built assets and passes everything else to the app. The body size and timeouts match the app's upload limits (10 files of 20 MB, 10 minutes).

```nginx
upstream cms {
    server 127.0.0.1:8000;
    keepalive 32;
}

server {
    listen 80;
    server_name cms.example.com;
    return 301 https://$host$request_uri;
}

server {
    listen 443 ssl;
    http2 on;
    server_name cms.example.com;

    ssl_certificate     /etc/letsencrypt/live/cms.example.com/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/cms.example.com/privkey.pem;

    client_max_body_size 210m;
    proxy_read_timeout 600s;
    proxy_send_timeout 600s;

    # Asset file names carry a content hash, so they can be cached for a year
    location /build/ {
        alias /srv/cms/public/build/;
        expires 1y;
        add_header Cache-Control "public, immutable";
        access_log off;
    }

    location / {
        proxy_pass http://cms;
        proxy_http_version 1.1;
        proxy_set_header Connection "";
        proxy_set_header Host              $host;
        proxy_set_header X-Real-IP         $remote_addr;
        proxy_set_header X-Forwarded-For   $remote_addr;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_set_header X-Forwarded-Host  $host;
    }
}
```

`X-Forwarded-For` is set to the client's address rather than appended to, so a client can't claim a different IP. Uploaded files under `/storage/` are left to the app, which sends them with its security headers.

The app ignores `X-Forwarded-*` headers from proxies it doesn't trust. Trust nginx in `src/app.rs`, inside `.with_middleware(...)`, so generated URLs use `https://` and rate limits and the audit log see each client's real IP:

```rust
middleware.trust_proxies(["127.0.0.1"]);
```

Then get a certificate and check the health route:

```bash
sudo certbot --nginx -d cms.example.com
sudo nginx -t && sudo systemctl reload nginx
curl -I https://cms.example.com/up      # 200 once the app is running
```

## License

MIT. See [LICENSE.md](LICENSE.md).
