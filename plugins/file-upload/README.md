# File Upload

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Sends files you attach to a host of your choosing instead of Discord, and puts the link in your message: Zipline, E-Z Host, Nest, Catbox, Litterbox (files that expire), 0x0.st, GoFile, tmpfiles.org, buzzheavier, temp.sh, filebin, PixelVault, PixelDrain, a ShareX custom uploader, WebDAV (Nextcloud, ownCloud) or your own server. Only files over a size you set, or every file. A port of Equicord's FileUpload.

**Port of** [FileUpload](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/fileUpload) (Equicord, by creations, keircn, ScattrdBlade, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Upload service | Zipline / E-Z Host / Nest / Catbox.moe / 0x0.st / Litterbox / GoFile / tmpfiles.org / buzzheavier.com / temp.sh / filebin.net / PixelVault / PixelDrain / ShareX Custom Uploader / WebDAV (Nextcloud/Owncloud) / My own server (default: Zipline). Choose where FileUpload sends new files. |
| Service URL | string. The URL of your Zipline instance. The first time, Yapfast asks you to allow its host. |
| Zipline token | string. Your Zipline API authorization token |
| Folder ID | string. Folder ID for uploads (leave empty for no folder) |
| Strip file extension | Switch, off by default. Remove the file extension from the generated URL |
| Save original file name | Switch, off by default. Whether the file name will be saved on Zipline and restored on download, regardless of the chosen URL format |
| E-Z Host API key | string. Your E-Z Host API key |
| Nest token | string. Your Nest API authorization token |
| Catbox userhash | string. Your Catbox userhash for account binding, leave empty for anonymous uploads. |
| Litterbox expiry | 1 hour / 12 hours / 24 hours / 72 hours (default: 24 hours). How long uploads are retained |
| GoFile token | string. Optional GoFile token to upload into your account. |
| PixelVault upload key | string. Your PixelVault authorization key. |
| PixelDrain API key | string. Optional PixelDrain API key for authenticated uploads. Leave empty for anonymous uploads. |
| ShareX custom uploader config | string. Paste your ShareX custom uploader JSON (.sxcu/.json). DestinationType must include FileUploader or ImageUploader. The first time, Yapfast asks you to allow its host. |
| Server URL | string. Base WebDAV URL (e.g. https://nextcloud.example.com/remote.php/dav/files/username). The first time, Yapfast asks you to allow its host. |
| Username | string. WebDAV username |
| Password or app token | string. WebDAV password or app token |
| Upload directory | string. Optional subdirectory on the server to upload into (e.g. uploads) |
| Server type | Nextcloud / ownCloud / Generic WebDAV (default: Nextcloud). Select your WebDAV server type. Nextcloud and ownCloud will create a public share link. Generic returns the raw file URL. |
| Share link format | Share Page / Direct Download / Markdown Link (default: Share Page). How to return the public share link. Share Page links to a web page; Direct Download links straight to the file; Markdown Link wraps the share page in a clickable filename. |
| Server's upload address | string. The first time, Yapfast asks you to allow its host. |
| The file's form field | string, default file |
| Header name, for a token | string. Such as Authorization. Empty sends none. |
| Header value | string |
| Where the link is in the answer | string. Empty: the answer is the link. For JSON, a dotted path such as files.0.url (Zipline). |
| Strip query parameters | Switch, off by default. Strip query parameters from the uploaded file URL. |
| Use embed proxy | Switch, off by default. Wrap uploaded video links with discord.nfp.is, an embed proxy service, for better Discord previews. The proxy sees every video link it wraps. |
| Preserve original filename | Switch, on by default. Use the original filename instead of naming uploads as upload.ext. |
| Auto copy URL | Switch, on by default. Automatically copy the uploaded file URL to clipboard. |
| Insert URL into chat input | Switch, off by default. After upload, insert the resulting URL into the current chat input. Off, the file leaves the message and only its link is copied or shown. |
| Format inserted URL | Switch, off by default. Wrap inserted URLs in angle brackets to avoid Discord preview embedding. |
| Put the link in spoiler bars | Switch, off by default |
| Respect Discord file size limit | Files over the size below / Every file (default: Files over the size below). Use FileUpload only for files larger than your current Discord upload limit. |
| Discord limit override (MB) | number, default 10. Manual Discord file size limit in MB. 10 is Discord's limit without Nitro. |
| Allowed file types | string. Comma-separated list of extensions (e.g. png,jpg,gif). Leave empty to allow all. |

## Permissions

- `uploads.intercept`: can read and change files you upload, or send them to another site instead
- `network`: connects to the sites it lists, and can have Discord open links to them as you
- `clipboard.write`: copy text to your clipboard when you click something in it
- hosts: `catbox.moe`, `litterbox.catbox.moe`, `0x0.st`, `api.e-z.host`, `nest.rip`, `upload.gofile.io`, `tmpfiles.org`, `w.buzzheavier.com`, `temp.sh`, `filebin.net`, `pixelvault.co`, `pixeldrain.com`

## What differs from the original

- Zipline, E-Z Host, Nest, Catbox (with your userhash), Litterbox, 0x0.st, GoFile, tmpfiles.org, buzzheavier, temp.sh, filebin, PixelVault, PixelDrain, a ShareX custom uploader (multipart, binary or JSON body; its URL and ErrorMessage templates), WebDAV (Nextcloud and ownCloud share links, or the plain file) and any other server you give, with a dotted path into its JSON answer.
- Not Encrypting.host (it needs a random password, and a plugin has no random source) and not S3-compatible storage (it needs request signing the plugin doesn't do).
- filebin bin names are a hash of the time and the file, not random: someone who guesses both could find the bin.
- Zipline is the default host, as in Equicord, and it needs a server of your own first: until you set its address nothing uploads (pick another host to start at once). Auto Copy URL is on and Insert URL into Chat Input off, as in Equicord.
- No fallback hosts, no APNG to GIF, no CORS proxy, no upload timeout and no way to tell picked, pasted or dropped files apart (Bypass Discord Upload Button, Auto Upload Pasted Files): the plugin system's upload hook and http.fetch don't carry them. The Discord limit is the size you set (10 MB by default), not detected.
- The embed proxy is discord.nfp.is only. ShareX configs are pasted (Validate checks one), not imported from a file.
- Your own server's, Zipline's, WebDAV's and ShareX's hosts are allowed in a dialog the first time, since the manifest can't list them.
