# Hosting

| Address | Host | Files |
|---|---|---|
| `plumblinebible.org` | Cloudflare | [cloudflare/](cloudflare/) |
| `plumblinebible.ch` | one Hetzner server running Caddy | [hetzner/](hetzner/) |

Both addresses serve the same build. The .org's domain and DNS are at
Cloudflare, and the .ch's are at Infomaniak.

Each `www` name redirects to the name without it, so a reader's notes are
never split between the two. On the .ch the Caddyfile does it. On the .org a
Redirect Rule in the Cloudflare dashboard does it.

## Releases

A release (`.github/workflows/release.yml`) builds the site and then:

1. It attaches `SHA256SUMS`, a checksum of every file, to the GitHub Release.
2. It copies the site to the Hetzner server with rsync.
3. It deploys the site to Cloudflare with
   [cloudflare/deploy.sh](cloudflare/deploy.sh).
4. It runs [hetzner/check-site.sh](hetzner/check-site.sh) on both addresses.

The same check runs every morning (`.github/workflows/site-check.yml`). It
fails when a served file differs from `SHA256SUMS`, when a certificate is
about to expire, or when the security headers are wrong.

## Secrets

| Secret | Value |
|---|---|
| `MIRROR_HOST` | the Hetzner server's address |
| `MIRROR_SSH_KEY` | the private key the release logs in with |
| `MIRROR_KNOWN_HOSTS` | the output of `ssh-keyscan -H <address>` |
| `CLOUDFLARE_API_TOKEN` | a token with Workers Scripts edit on the account and Workers Routes edit on the .org zone |
| `CLOUDFLARE_ACCOUNT_ID` | the Cloudflare account's id |

## Cloudflare

The .org is a Worker named `plumbline` that serves the site's files and runs
no code. Its settings are in [cloudflare/wrangler.toml](cloudflare/wrangler.toml).
The .org's DNS records must be set to Proxied for the Worker to answer.

Cloudflare takes no file over 25 MiB, so the site archive is not uploaded. The
Backup dialog on the .org downloads the copy on the .ch.

## The Hetzner server

The server is built by pasting [hetzner/cloud-init.yaml](hetzner/cloud-init.yaml)
into Hetzner's cloud-config field, with the two SSH keys in it replaced. It has
two logins: `deploy` is yours and has sudo, and `release` is the release
workflow's and can only write to `/srv/plumbline`.

To upload the site by hand:

```sh
rsync -az --delete --exclude CNAME --rsync-path="sudo -u release rsync" apps/web/dist/ deploy@<address>:/srv/plumbline/
```

## Security headers

The headers for both hosts are written once, in the Caddyfile inside
[hetzner/cloud-init.yaml](hetzner/cloud-init.yaml). To change one:

1. Edit it there and make the browser tests pass.
2. Put the new Caddyfile on the Hetzner server:

   ```sh
   ops/hetzner/caddyfile.sh | ssh deploy@<address> 'sudo tee /etc/caddy/Caddyfile >/dev/null && sudo caddy validate --config /etc/caddy/Caddyfile && sudo systemctl reload caddy'
   ```

3. Merge with a version bump. The release gives Cloudflare the new headers.

## Checking a host by hand

```sh
gh release download --pattern SHA256SUMS --dir /tmp/sums
ops/hetzner/check-site.sh https://plumblinebible.ch /tmp/sums/SHA256SUMS
EXPECT_ADDRS=any SKIP="archive.json plumbline-site.tar.gz" ops/hetzner/check-site.sh https://plumblinebible.org /tmp/sums/SHA256SUMS
```
