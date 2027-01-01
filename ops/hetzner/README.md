# Hosting

The site is served at two addresses by two unrelated companies.

| Address | Served by | Domain and DNS | Config |
|---|---|---|---|
| `plumblinebible.org` | Cloudflare, in the United States | Cloudflare | [ops/cloudflare/](../cloudflare/) |
| `plumblinebible.ch` | one Hetzner server in Helsinki, running Caddy | Infomaniak | [cloud-init.yaml](cloud-init.yaml) |

Both serve the same files. A browser treats them as two separate sites, so a
reader's notes on one are not on the other.

## What a release does

`.github/workflows/release.yml` builds the site and then does this:

1. It lists a checksum for every file and attaches the list to the GitHub
   Release as `SHA256SUMS`.
2. It copies the files to the Hetzner server.
3. It deploys the files to Cloudflare.
4. It downloads every file from both addresses and compares each with
   `SHA256SUMS`.

It needs these repository secrets. A host with no secret is skipped.

| Secret | What |
|---|---|
| `MIRROR_HOST` | the Hetzner server's hostname or IP |
| `MIRROR_SSH_KEY` | the private half of the release key |
| `MIRROR_KNOWN_HOSTS` | the output of `ssh-keyscan -H <host>` |
| `CLOUDFLARE_API_TOKEN` | a token from the "Edit Cloudflare Workers" template, limited to the account and the .org zone |
| `CLOUDFLARE_ACCOUNT_ID` | the account that holds the .org zone |

## The daily check

`.github/workflows/site-check.yml` runs [check-site.sh](check-site.sh) against
both addresses every morning. A failure is emailed by GitHub. The check fails
when:

- A served file differs from the latest release's `SHA256SUMS`, or is missing.
- A certificate expires within 14 days.
- The security headers differ from the ones in cloud-init.yaml.
- The .ch does not resolve to the Hetzner server's addresses.

To run it by hand:

```sh
gh release download --pattern SHA256SUMS --dir /tmp/plumbline-sums
ops/hetzner/check-site.sh https://plumblinebible.ch /tmp/plumbline-sums/SHA256SUMS
EXPECT_ADDRS=any SKIP="archive.json plumbline-site.tar.gz" \
  ops/hetzner/check-site.sh https://plumblinebible.org /tmp/plumbline-sums/SHA256SUMS
```

## Changing a security header

The Caddyfile inside [cloud-init.yaml](cloud-init.yaml) is the one place the
headers are written. Cloudflare's headers and the browser tests' headers are
generated from it.

1. Edit the Caddyfile in cloud-init.yaml and make the browser tests pass.
   `apps/web/e2e/csp.spec.ts` prints the new hash when an inline script in
   `index.html` or `404.html` changes.
2. Put the new Caddyfile on the Hetzner server before merging:

   ```sh
   ops/hetzner/caddyfile.sh | ssh deploy@<host> 'sudo cp /etc/caddy/Caddyfile /etc/caddy/Caddyfile.bak && sudo tee /etc/caddy/Caddyfile >/dev/null && sudo caddy validate --config /etc/caddy/Caddyfile && sudo systemctl reload caddy'
   ops/hetzner/check-site.sh https://plumblinebible.ch
   ```

3. Merge with a version bump. The release gives Cloudflare the new headers.

## Cloudflare

The .org is a Cloudflare Worker named `plumbline` that holds the site's files
and runs no code ([wrangler.toml](../cloudflare/wrangler.toml)).
[deploy.sh](../cloudflare/deploy.sh) uploads a built `dist` to it. The upload
differs from `dist` in three ways:

- `_headers` is added. It holds the headers from the Caddyfile.
- `plumbline-site.tar.gz` is left out, because Cloudflare takes no file over
  25 MiB. The Backup dialog on the .org downloads it from the .ch.
- `CNAME` is left out.

The Cloudflare workflow in the Actions tab uploads the latest release again
without rebuilding it. With **trial** ticked it uploads to a test address on
workers.dev and leaves the .org alone.

### Moving the .org to Cloudflare

The .org is served by the Hetzner server until these steps are done. Do them
in one sitting, because a release between steps 1 and 4 fails.

1. Set the two Cloudflare secrets:

   ```sh
   gh secret set CLOUDFLARE_API_TOKEN
   gh secret set CLOUDFLARE_ACCOUNT_ID
   ```

2. In the .org zone's settings, turn Always Use HTTPS on. Turn Rocket Loader,
   Email Address Obfuscation, the automatic Web Analytics snippet and HSTS
   off.
3. Run the Cloudflare workflow with **trial** ticked. Open the address it
   prints and check it:

   ```sh
   gh release download --pattern SHA256SUMS --dir /tmp/plumbline-sums
   WWW=no EXPECT_ADDRS=any SKIP="archive.json plumbline-site.tar.gz" \
     ops/hetzner/check-site.sh https://plumbline-trial.<subdomain>.workers.dev /tmp/plumbline-sums/SHA256SUMS
   ```

4. Delete the A and AAAA records of `plumblinebible.org` and `www`. Then run
   the Cloudflare workflow with trial unticked. The .org is down between the
   two.
5. Put the Caddyfile on the Hetzner server with the command under
   [Changing a security header](#changing-a-security-header). It now names
   only the .ch.
6. Delete the `plumbline-trial` Worker.

## The Hetzner server

It is a Hetzner CPX02 with Debian 13. It is built by pasting
[cloud-init.yaml](cloud-init.yaml) into Hetzner's cloud-config field, with the
two keys under `ssh_authorized_keys` replaced by real ones. That file sets up
all of this:

- `deploy` is the maintainer's login and has sudo.
- `release` is the login the release workflow uses. It can write to
  `/srv/plumbline`, where the site is, and do nothing else.
- Logins are by SSH key only, and root is locked.
- The firewall allows ports 22, 80 and 443.
- Security updates install themselves, and the server reboots at 04:30 UTC
  when one needs it.
- Caddy serves `/srv/plumbline` and renews its own certificates.

### The release key

The release workflow logs in as `release` with this key.

```sh
ssh-keygen -t ed25519 -f mirror-ci -N "" -C "plumbline release"
```

Put `mirror-ci.pub` on one line of `/home/release/.ssh/authorized_keys` on the
server, with this restriction in front:

```
restrict,command="/usr/bin/rrsync -wo /srv/plumbline" ssh-ed25519 AAAA... plumbline release
```

Put the contents of `mirror-ci` in the `MIRROR_SSH_KEY` secret, then delete
both local files. If the key leaks, remove that line and make a new key.

### Uploading by hand

```sh
rsync -az --delete --exclude CNAME --rsync-path="sudo -u release rsync" apps/web/dist/ deploy@<host>:/srv/plumbline/
```

### Replacing the server

A new server has new addresses, so three things change:

- The .ch's A and AAAA records at Infomaniak are replaced.
- The `MIRROR_HOST` and `MIRROR_KNOWN_HOSTS` secrets are replaced.
- `expect_addrs` in [check-site.sh](check-site.sh) is edited.

## The site archive

Every release also builds `plumbline-site.tar.gz`, the whole site in one file
for anyone to keep or host. It is linked from the Backup dialog. The .ch serves it,
and the daily check proves it intact.
