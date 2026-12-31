# The servers

Plumbline is served from two places that share nothing. `plumblinebible.org`
is served by Cloudflare in the United States, as a Worker that holds static
files and runs no code ([Cloudflare](#cloudflare) below). `plumblinebible.ch`
is served from Europe by boxes running Caddy: one at Hetzner Cloud in
Helsinki, and a second at Infomaniak Public Cloud in Switzerland once
[BOX-TWO.md](BOX-TWO.md) has been walked. The .org is registered and
DNS-hosted at Cloudflare; the .ch at Infomaniak (since 2026-10), under a
different registry, registrar, DNS host and web host, so a name survives what
takes the other. Each name is its own browser origin, so a reader's notes and
settings on one do not appear on the other; share links and QR codes name the
.org unless the reader picked the .ch on the Share screen, and About lists
both. Nothing on either host is private: each holds the public bundle and the
public data pack, and the release workflow rebuilds both from source.

## The box

The boxes serve the .ch. Both are the same build: one small shared-vCPU server (a Hetzner CPX02,
the smallest Infomaniak flavour; 1 GB is plenty: Caddy serving static files),
Debian 13, public IPv4 + IPv6, the provider's firewall or security group
allowing inbound TCP 22/80/443 only, built from
[cloud-init.yaml](cloud-init.yaml) pasted into the console's cloud-config /
user-data field. What that gives:

- a `deploy` user (the maintainer, sudo) and a `release` user (owns the web
  root, no sudo), both key-only; root locked, passwords off, forwarding off,
  those two the only users sshd admits. The release workflow's key is in
  `release` alone and bound to `rrsync -wo /srv/plumbline`: it can rsync into
  the web root and do nothing else — not read it back, not open a shell, and
  with no sudo on the account, not reach the rest of the box through a flaw in
  the rsync receiver either
- ufw default-deny with 22/80/443; fail2ban on sshd
- unattended security upgrades, rebooting at 04:30 UTC when a kernel asks
- Caddy from its own apt repository (key pinned in the cloud-init), which the
  unattended upgrades follow too, so it stays current rather than on Debian's
  version
- Caddy sandboxed by a systemd drop-in: read-only filesystem except
  `/var/lib/caddy` (its certificates), no new privileges, service syscalls only
- Caddy as an unprivileged service, root `/srv/plumbline`, HTTPS for the .ch and
  its www with certificates it fetches and renews itself, a year of immutable
  caching on the content-addressed `/pack/`, `no-cache` on the shell files so
  an update lands, the version header stripped, HSTS, and a Content-Security-Policy
  that allows the app's own origin and nothing else (see
  [The headers](#the-headers))

Replace the two keys under `ssh_authorized_keys` and the `<other box IPv4>`
in the Caddyfile when rebuilding. A rebuilt box gets new addresses, so: take
the old ones out of the .ch zone at Infomaniak and put the new ones in, update that box's host secret (`MIRROR_HOST` or
`MIRROR2_HOST`) and its lines in `MIRROR_KNOWN_HOSTS`, update `expect_addrs`
in [check-site.sh](check-site.sh), and update the forward address in the
OTHER box's Caddyfile. Then copy the live site onto it before it goes into
DNS (below); Caddy fetches its certificates as soon as it is reloaded with
the real hostnames, through the other box's forward.

## Two boxes

Adding the second box: [box-two.sh](box-two.sh) walks it interactively, and
[BOX-TWO.md](BOX-TWO.md) is the same steps written out. Two
things need saying about it that one box never needed.

**Certificates.** Each box fetches its own, and a certificate challenge
arrives at whichever box DNS hands out. Caddy answers its own challenge tokens
on port 80 before any route, and the Caddyfile's plain-HTTP block forwards
the tokens it does not know to the other box, which does. So each box names
the other's IPv4 there, and a box can get its certificates before DNS names
it at all: every challenge lands on the box DNS does name and is forwarded.
`journalctl -u caddy -f` shows the two names being obtained.

A box in DNS with nothing in `/srv/plumbline` serves 404s
to half the readers, so a new box is filled before its records go in, by hand
from the live one (the release user cannot read the site back, so this goes
through `deploy` both ways):

```sh
rsync -az deploy@<live box>:/srv/plumbline/ /tmp/site/
rsync -az --rsync-path="sudo -u release rsync" /tmp/site/ deploy@<new box>:/srv/plumbline/
BACKEND=<new box IPv4> ops/hetzner/check-site.sh https://plumblinebible.ch
```

After that the release keeps both boxes identical: it uploads to every box
before checking any (a reader round-robined between a new shell and an old
box's assets is a broken boot), and both uploads must succeed. A box that is
gone comes out of the .ch zone by hand and the job is re-run; the TTL on the
address records is 60 s for that reason.

## Releases land here on their own

`.github/workflows/release.yml` checksums every file in `dist` and attaches
the list to the GitHub Release as `SHA256SUMS`, rsyncs `dist` to every box,
runs [check-site.sh](check-site.sh) once per box, pinned to its address, to
prove each is serving exactly those bytes. It then deploys the same build to
Cloudflare and proves the .org the same way. It needs the repository secrets
below; without them the upload and check are skipped, so a fork deploys
nothing. The `MIRROR_` names date from when the first box was a mirror.

| Secret | What |
|---|---|
| `MIRROR_HOST` | the first box's hostname or IP |
| `MIRROR2_HOST` | the second box's; empty means one box |
| `MIRROR_SSH_KEY` | the PRIVATE half of one key made for this and nothing else, whose public half is in `/home/release/.ssh/authorized_keys` on every box, bound to rrsync as below |
| `MIRROR_KNOWN_HOSTS` | every box's host keys, so the workflow talks only to them: `ssh-keyscan -H <host> 2>/dev/null` for each, concatenated |
| `CLOUDFLARE_API_TOKEN` | a token that can deploy the Worker and attach the .org to it; empty means Cloudflare is skipped |
| `CLOUDFLARE_ACCOUNT_ID` | the Cloudflare account that holds the .org zone |

To mint the deploy key: `ssh-keygen -t ed25519 -f mirror-ci -N "" -C "plumbline release"`,
put `mirror-ci.pub` on one line of `/home/release/.ssh/authorized_keys` with
the restriction in front of it, the contents of `mirror-ci` in the secret, then
delete both local files:

```
restrict,command="/usr/bin/rrsync -wo /srv/plumbline" ssh-ed25519 AAAA... plumbline release
```

`restrict` is no forwarding and no pty; rrsync (from the rsync package)
refuses every command but an rsync server rooted at `/srv/plumbline`, and
`-wo` refuses to send anything back. A leaked key can overwrite the public
site and nothing else, and the next release overwrites it again. rrsync reads
every path relative to that root, which is why the workflow's target is
`release@<host>:/`. If the key ever leaks, remove that line and rotate the
secret; nothing else is affected.

### Moving the release key to its own user (a box built before 2026-10-23)

The key used to sit in `deploy`'s `authorized_keys`, beside the maintainer's,
on an account with passwordless sudo. On such a box, as `deploy`, before
tagging a release that targets `release@`:

```sh
sudo adduser --disabled-password --gecos "" --shell /bin/sh release
sudo install -d -m 700 -o release -g release /home/release/.ssh
grep 'plumbline release$' ~/.ssh/authorized_keys | sudo install -m 600 -o release -g release /dev/stdin /home/release/.ssh/authorized_keys
sudo cat /home/release/.ssh/authorized_keys          # one line, starting restrict,command=
sed -i '/plumbline release$/d' ~/.ssh/authorized_keys
sudo chown -R release:release /srv/plumbline
sudo sed -i 's/^AllowUsers deploy$/AllowUsers deploy release/' /etc/ssh/sshd_config.d/10-hardening.conf
sudo sshd -t && sudo systemctl reload ssh
```

Then, from a second terminal, confirm `ssh deploy@<host>` still works before
closing the first. The secrets do not change: same key, same host. The first
release after this is the test of it; an upload refused there is this list
done in the wrong order, and `gh run rerun <run-id> --failed` resumes once the
box is right.

By hand, with your own (unrestricted) key, the same upload is

```sh
rsync -az --delete --exclude CNAME --rsync-path="sudo -u release rsync" -e "ssh -i ~/.ssh/<your key>" apps/web/dist/ deploy@<host>:/srv/plumbline/
```

## Cloudflare

The .org is a Worker named `plumbline` with static assets and no script
([wrangler.toml](../cloudflare/wrangler.toml)). A request for a file is
answered from Cloudflare's edge and is not billed, and nothing of ours runs.

[deploy.sh](../cloudflare/deploy.sh) takes a built `dist`. It calls
[stage.sh](../cloudflare/stage.sh), which copies `dist` to
`ops/cloudflare/site`, and then runs a pinned `wrangler deploy`. A deploy
replaces every file at once, so a reader never meets a new shell beside old
assets. The staged copy differs from `dist` in three ways:

- `_headers` is added. [headers.sh](../cloudflare/headers.sh) writes it from
  the Caddyfile in [cloud-init.yaml](cloud-init.yaml), so the security headers
  and the cache rules have one source for both hosts. Cloudflare reads the
  file and does not serve it.
- `plumbline-site.tar.gz` is left out, because Cloudflare takes no file over
  25 MiB. `archive.json` is rewritten to name the archive on the .ch, so the
  Backup dialog on the .org downloads it from there.
- `CNAME` is left out, as it is on the boxes.

Cloudflare answers `/index.html` and `/404.html` with a 307 to the same page
without the suffix, and every other path as the boxes do. The shell follows
the redirect, and the checker fetches with `-L`.

### Moving the .org to Cloudflare

Until these steps are done the .org is still served by the boxes, and the
release skips Cloudflare because the token is absent. The reader's notes and
settings stay where they are, since the origin does not change.

1. In Cloudflare, make an API token from the "Edit Cloudflare Workers"
   template, limited to this account and the plumblinebible.org zone. Store
   it and the account id:

   ```sh
   gh secret set CLOUDFLARE_API_TOKEN
   gh secret set CLOUDFLARE_ACCOUNT_ID
   ```

   A release that runs after this and before step 4 fails at the deploy, so
   do the steps in one sitting.
2. On the plumblinebible.org zone, turn Always Use HTTPS on. Turn Rocket
   Loader, Email Address Obfuscation and the automatic Web Analytics snippet
   off: each rewrites the page, which breaks the checksums and the
   Content-Security-Policy. Leave the zone's own HSTS setting off, because
   `_headers` already sends the header.
3. Run the Cloudflare workflow from the Actions tab with **trial** ticked. It
   copies the released site from the .ch, proves every byte against the
   release's `SHA256SUMS`, and deploys it to `plumbline-trial` on the
   account's workers.dev address, which the run prints. Check it:

   ```sh
   gh release download --pattern SHA256SUMS --dir /tmp/plumbline-sums
   WWW=no EXPECT_ADDRS=any SKIP="archive.json plumbline-site.tar.gz" \
     ops/hetzner/check-site.sh https://plumbline-trial.<subdomain>.workers.dev /tmp/plumbline-sums/SHA256SUMS
   ```

   Open it in a browser too.
4. Delete the A and AAAA records of `plumblinebible.org` and `www` in the
   zone, then run the Cloudflare workflow again with trial unticked. It
   attaches both names to the Worker, Cloudflare issues their certificate,
   and the run ends with the checker on the .org. The .org does not answer
   between the delete and the deploy; an installed app keeps working offline.
5. Put the Caddyfile without the .org names on each box, as under
   [The headers](#the-headers). A box can no longer renew a certificate for
   the .org.
6. Delete the `plumbline-trial` Worker in the Cloudflare dashboard.

To go back, delete the Worker's two custom domains, add the boxes' A and AAAA
records again, and put the four-name Caddyfile from before this change on
each box.

## The archive

Every release puts the whole served site in one file beside it,
`plumbline-site.tar.gz`, linked from the Backup dialog ("Download the site to
keep or host yourself"), for anyone who wants Plumbline with or without us: the served
files, a `README.txt` saying how to serve them (any static server over HTTPS,
or `python3 -m http.server` on localhost), and their own `SHA256SUMS`. The
release builds it reproducibly from `dist` (see release.yml) and lists it in
the release's SHA256SUMS like every other file, so the daily check proves the
archive intact; `archive.json` beside it carries its size for the Backup row,
and Backup hides the row where no release built one (a local build). The
service worker never caches it. Nothing in it points at GitHub.

## The headers

The Caddyfile in [cloud-init.yaml](cloud-init.yaml) is the source for the
security headers on both hosts, and each is held to it: [check-site.sh](check-site.sh)
reads the `Content-Security-Policy` out of that file and fails unless the site
serves exactly it, plus HSTS and nosniff, on `/` and on a 404 (Caddy's error
handler is a second chain, which is why the `(security)` snippet is imported
twice). `apps/web/vite.config.ts` reads the same line and `vite preview`
serves it, so the whole Playwright suite runs under the production policy and
`apps/web/e2e/csp.spec.ts` re-derives the two script hashes in it from the
build.

So changing a header is: edit cloud-init.yaml, make the suite pass, then put
the new Caddyfile on the box before merging, or the next daily check fails.
Cloudflare takes the new headers with the release's own deploy, so a header
change ships in a release:

```sh
ops/hetzner/caddyfile.sh <other box IPv4> | ssh deploy@<host> 'sudo cp /etc/caddy/Caddyfile /etc/caddy/Caddyfile.bak && sudo tee /etc/caddy/Caddyfile >/dev/null && sudo caddy validate --config /etc/caddy/Caddyfile && sudo systemctl reload caddy'
BACKEND=<host> ops/hetzner/check-site.sh https://plumblinebible.ch   # headers, DNS, availability
```

Run it on each box. [caddyfile.sh](caddyfile.sh) prints the `content:` block of
cloud-init.yaml with `:80` replaced by the two .ch hostnames and the challenge
forward pointed at the other box, which is exactly what a live box runs. The
inline scripts in `apps/web/index.html` (the
theme) and `apps/web/public/404.html` (the redirect) are the two hashes in the
policy; edit either and its hash must follow (the spec prints the new one).

## Knowing it is up

`.github/workflows/site-check.yml` runs the same check every morning (07:17
UTC, after the boxes' unattended upgrade), once per box against the .ch and
once against the .org, and can be run by hand from the Actions tab. A failure
is emailed by GitHub. It fails when:

- the .ch or its www stops resolving to exactly the boxes' addresses (a
  hijacked DNS record, with the boxes untouched). The .org's addresses are
  Cloudflare's and change, so they are not checked
- any served file differs from the latest release's `SHA256SUMS`, or is
  missing; the list lives on GitHub, so whoever controls a host cannot
  rewrite it to match. On the .org the archive and `archive.json` are left
  out, since Cloudflare does not hold the first and stages the second
- a certificate is within 14 days of expiry, which means its renewal is
  failing
- the served security headers differ from cloud-init.yaml's, on `/` or on a
  404 (a hand edit on a box, a Caddy upgrade changing how `header` composes,
  or a Cloudflare setting)

It cannot catch a host that serves GitHub's runners the real files and everyone
else something else; the hardening above is the defence against that. For
warning of a certificate issued for the domain anywhere else, sign the domain
up for a certificate-transparency alert (Cert Spotter's is free).

Locally, with or without a release's checksums:

```sh
gh release download --pattern SHA256SUMS --dir /tmp/plumbline-sums
ops/hetzner/check-site.sh https://plumblinebible.ch /tmp/plumbline-sums/SHA256SUMS
ops/hetzner/check-site.sh https://plumblinebible.ch   # availability only
EXPECT_ADDRS=any SKIP="archive.json plumbline-site.tar.gz" \
  ops/hetzner/check-site.sh https://plumblinebible.org /tmp/plumbline-sums/SHA256SUMS
```
