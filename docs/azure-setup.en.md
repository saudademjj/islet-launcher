# Microsoft Sign-In & Azure App Registration

[简体中文](azure-setup.md)

Islet is an independent, third-party launcher for Minecraft: Java Edition. It authenticates exclusively through official Microsoft OAuth 2.0 (external-browser PKCE loopback or device code flow) and Xbox Live, and verifies Minecraft: Java Edition ownership via Mojang's official APIs before every launch. Offline accounts and third-party authentication services are not supported.

Official releases embed Islet's Mojang-approved Azure Application (client) ID, so Microsoft sign-in works out of the box without any extra setup. If you build Islet from source and want your own identity, supply your own Mojang-approved Azure App Registration via the `MC_LAUNCHER_CLIENT_ID` build-time environment variable or in **Settings → Microsoft sign-in**. Never reuse another launcher's Client ID.

> [!IMPORTANT]
> Only needed for custom source builds: newly registered Azure apps cannot access the Minecraft authentication API (`login_with_xbox`) until approved by Mojang through [aka.ms/mce-reviewappid](https://aka.ms/mce-reviewappid).

## Registering Your Own Azure App (for Self-Hosted Builds)

1. Open the [Azure Portal](https://portal.azure.com/) and sign in with your Microsoft account.
2. Go to **Microsoft Entra ID → App registrations → New registration**.
3. Configure:
   - **Name**: Your application name (must not include "Minecraft" or Mojang trademarks).
   - **Supported account types**: **Personal Microsoft accounts only**.
   - **Redirect URI**: Platform **Mobile and desktop applications**, URI `http://localhost/callback`.
4. Click **Register** and copy the **Application (client) ID** (GUID).
5. Open **Authentication**:
   - Confirm `http://localhost/callback` is listed under **Mobile and desktop applications**.
   - Set **Allow public client flows** to **Yes** and save.
6. No client secret is needed. At sign-in time Islet requests `XboxLive.signin offline_access` with PKCE (`S256`).
7. Submit your Application (client) ID and Tenant ID for Minecraft API access at [aka.ms/mce-reviewappid](https://aka.ms/mce-reviewappid).

## Why `http://localhost/callback`

During browser sign-in, Islet starts a temporary local loopback listener on `127.0.0.1` with an ephemeral port and fixed `/callback` path (RFC 8252). Microsoft Entra ID permits any loopback port for registered `http://localhost/callback` desktop redirect URIs. If a local firewall blocks loopback callbacks, choose **Device code** sign-in instead.

## Security & Token Storage

- Passwords are entered strictly on Microsoft's official sign-in pages in the system browser; Islet never embeds a login WebView or sees user passwords.
- OAuth refresh tokens are stored exclusively in the operating system credential store (Windows Credential Manager, macOS Keychain, or Linux Secret Service).
- Minecraft access tokens are kept in memory only and never written to disk or included in uploaded logs.

---

NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.
