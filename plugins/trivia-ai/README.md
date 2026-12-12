# Trivia AI

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A message's menu row, Answer with AI, that sends the message (and as many before it as you choose) to an AI service with your own API key, then puts the answer in your composer, shows it, or sends it. The message text leaves your computer for the service you pick. A port of Equicord's TriviaAI.

**Port of** [TriviaAI](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/triviaAI) (Equicord, by yash, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Api Key | string. API Key. Kept with this plugin's settings and sent only to the endpoint below. |
| Model | string, default google/gemini-3-flash-preview. AI Model to use. As the service names it, such as google/gemini-3-flash-preview on OpenRouter. |
| Max Tokens | integer, default 500. Maximum number of tokens in the response. |
| Endpoint | OpenRouter / OpenAI / Groq / Google Gemini / Mistral / DeepSeek / Together (default: OpenRouter). OpenAI Compatible AI Endpoint. |
| Context | integer, default 0. Number of previous messages to include as context. |
| Pass Message Author Name | Switch, on by default. Prepend the author's name to the message content when passing it to the AI. This can help the AI distinguish between different users in a conversation. |
| Treat Self As Assistant | Switch, off by default. When enabled, your own messages will be treated as assistant messages in the context. This causes some models to start generating fanfic. |
| Mode | Auto Reply / Replace Chatbar Text / Show It To Me (default: Replace Chatbar Text). How should answers be handled? |

## Permissions

- `network`: connects to the sites it lists, and can have Discord open links to them as you
- `messages.read`: reads your messages
- `servers.read`: reads server details
- `messages.send`: can send messages as you
- `storage`: keeps its own data
- hosts: `openrouter.ai`, `api.openai.com`, `api.groq.com`, `generativelanguage.googleapis.com`, `api.mistral.ai`, `api.deepseek.com`, `api.together.xyz`

## What differs from the original

- Yapfast lets a plugin reach only the hosts its manifest lists, so the original's free-form endpoint is a list of OpenAI-compatible services (OpenRouter, OpenAI, Groq, Google Gemini, Mistral, DeepSeek, Together). A service that isn't listed, or one on your own computer, can't be used.
- The original's red-! error toast is Yapfast's plain toast.
- The answer goes to your composer, a dialog or the conversation, by your choice; a plugin's message can't be a reply, so the original's auto-reply is a message sent after it. The original's Clyde mode isn't here, and Support Images and Send Images As Base64 aren't here because a plugin is not given picture addresses.
- With a slow service the click that asked may be too old for Yapfast to let the answer into your composer or the conversation; it is then shown in a dialog instead.
- Up to 100 earlier messages (all one read of the conversation gives) can go as context.
- The API Key field shows what you type: Yapfast's settings have no hidden field for secrets.
- System Prompt is a text area on the plugin's settings page, kept in the plugin's storage, since a manifest setting is one line.

## Notes

- PRIVACY: the text of the message, and of any earlier messages you ask to send as context, is sent to the AI service you pick, with your API key. Don't use it on messages you wouldn't share with that service.
