# EduTalent public marketing site

The website at the root domain is a standalone static bundle, not a path or process served by the protected EduTalent app. It defaults to Persian RTL at `/`, with bundled Vazirmatn and a server-rendered English version at `/en/`. The demo uses only fictional examples. Opening it makes no external API calls, collects no user information and does not sign in.

## Local review

```sh
node marketing/build.mjs
python3 -m http.server 4180 --directory marketing/dist
```

Open `http://localhost:4180`. Preview bundles use `noindex` and omit the app and sales links unless configured. This is not a privacy control: use an access-controlled host or deliver the offline archive directly. Test with `node --test marketing/tests/build.test.mjs`, and run browser checks with `node marketing/tests/browser.mjs` after installing the repository’s Playwright dependencies and Chromium in `tests/e2e`.

## Deploy after confirming the hostnames and sign-in route

Set `EDUTALENT_MARKETING_ORIGIN` to the verified HTTPS **root** origin, and `EDUTALENT_APP_ORIGIN` to the verified HTTPS origin at `app.<root>`. Set `EDUTALENT_SCHOOL_URL` only if an approved HTTPS school-inquiry destination exists. Then:

```sh
node marketing/build.mjs --production
```

Publish only the **contents** of `marketing/dist` in the root of the static marketing host. Do not mount that folder inside the application or change its routing, auth, cookie scope, or DNS. No hosting provider or real domain is assumed. Confirm that `/` and `/en/` work with TLS and that the sign-in link lands on the existing app. An optional inquiry link is only added if the destination is supplied, so there is no misleading or unconnected lead form.

The `Marketing site proof` workflow builds an unindexed preview archive and validates both layouts and the demo. It does not publish to any domain.
