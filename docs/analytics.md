# Analytics

The shared PostHog spec is `~/.agents/posthog/analytics-spec.md` on Cohen's Mac. It is the only copy: events,
super-properties, privacy rules and keys live there. Read it before changing analytics here.

## This repo

Spiral sends anonymous usage events to PostHog US. The site does not load PostHog.

- `apps/spiral-blood/guard/stats.blood` is all of it: the gates, the events and every field an event may carry. A field that is not in `Props` cannot be sent.
- `apps/spiral-blood/prefs/state.blood` holds the shared "Cohen Apps" `phc_` key. A `phx_` key is never committed.

Nothing is sent when the person opted out (Settings, "Share anonymous usage stats", on by default), on a test run, or without a key. Turning the switch off also drops events that have not gone out yet.

| Event | When |
| --- | --- |
| `picker_opened` | The tool picker is shown |
| `tool_chosen` | A tool is turned on. `tool` is `wallpaper` or `resume` |
| `activated` | Once per install. `activation` is `first_wallpaper_applied` or `first_resume_exported`, whichever comes first |

Every event carries `app`, `platform`, `version`, and the part of the app in front (`picker`, `wallpaper`, `resume`, `settings` or `activate`) in place of a URL. The id is random and tied to nothing. No event makes a person profile or looks up a place. Discarding the IP address is the PostHog project setting "Discard client IP data".

No event carries an email, a name, a file name, a path, document text, a wallpaper title or id, a search, a hostname or a license key.

There is no trial, so no `trial_started`. The licensing Worker captures `checkout_started` and `purchase`; a buy link carries the random id as `?ph=` while sharing is on. No other link does.
