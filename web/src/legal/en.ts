import type { TextosLegais } from "./tipos";

// EN-GB (from the PT-PT base text). Draft pending review by a lawyer.
export const en: TextosLegais = {
  rascunho:
    "Draft pending review by a lawyer. This text has not been legally validated yet and may change before launch. Fields in [ ] have not been filled in yet.",
  versao: "Version {VERSAO} (draft)",
  marcadores: {
    EMPRESA: "[COMPANY NAME]",
    NIF: "[TAX NUMBER]",
    MORADA: "[REGISTERED ADDRESS]",
    EMAIL: "[CONTACT EMAIL]",
    EMAIL_PRIVACIDADE: "[PRIVACY EMAIL]",
    RAL: "[ALTERNATIVE DISPUTE RESOLUTION BODY]",
  },
  nav: { termos: "Terms of Use", privacidade: "Privacy Policy", cookies: "Cookie Policy", rotulo: "Legal documents" },

  termos: {
    titulo: "Terms of Use",
    resumo: "The rules for using LapsMate: what the service is, what you can and can't do, and your rights.",
    secoes: [
      { t: "1. Who we are", p: ["LapsMate is a service provided by {EMPRESA}, tax number {NIF}, registered at {MORADA} (\"we\"). Contact: {EMAIL}."] },
      {
        t: "2. Acceptance",
        p: [
          "When you create an account, you accept these Terms and the Privacy Policy. We keep the version you accepted and the date on your account.",
          "If we change anything important, we'll tell you on the website or by email before the change takes effect and ask you to accept the new version.",
        ],
      },
      {
        t: "3. The service",
        p: [
          [
            "A Windows app that reads the telemetry compatible games publish (today, F1 25) and gives you voice guidance while you drive, with a live screen that only runs on your PC.",
            "A website with your sessions, laps, corner-by-corner analysis, challenges, training programmes, driver licence, the community setup library and, on paid plans, the debrief with your engineer.",
          ],
          "LapsMate is a training tool for sim racing. Its guidance is advice: you're responsible for your driving, your equipment and following the rules of each game, server or league.",
          "The app never reads or changes the games' memory: it only uses the telemetry they publish.",
          "We are not affiliated with Formula One Group, the FIA, EA, iRacing, Kunos Simulazioni or any other rights holder. Game names are used only to show compatibility.",
        ],
      },
      {
        t: "4. Your account",
        p: [
          [
            "You must be at least 16.",
            "For now, the service is only available to people living in a European Union country or in Brazil.",
            "The details you give when you sign up must be true. Your account is personal.",
            "You sign in with a link sent to your email (there's no password). You're responsible for keeping access to your email secure.",
          ],
        ],
      },
      {
        t: "5. Plans and payments",
        p: [
          "The free plan is available. The paid plans (Pro and Team) and payments are not open yet.",
          "Before they open, these Terms will be updated with prices, renewal, cancellation and your right of withdrawal (14 days in the European Union; 7 days in Brazil), and you'll have to accept them before you pay.",
        ],
      },
      {
        t: "6. The AI engineer",
        p: [
          "The debrief on the website uses an artificial intelligence model to reply. Replies are generated automatically from your session data and can be wrong: check setup suggestions on track before you rely on them.",
          "On-track guidance comes from rules in the app, based on telemetry, and can also be wrong.",
        ],
      },
      {
        t: "7. Acceptable use",
        p: [
          "You must not: use the service to cheat or break the games' rules; try to access other users' data; attack or overload the service; reverse-engineer the cloud service; resell access; share setups, text or names that are illegal, offensive or belong to others without permission.",
        ],
      },
      {
        t: "8. What you share",
        p: [
          "The setups you share in the library and your public licence card (if you turn it on) remain yours. You give us a free licence to show them on the service, with your public name, while they're shared.",
          "You can remove a shared setup or make your licence private at any time. Anyone who has already copied a setup's values keeps them after you remove it. What is public is listed in section 4 of the Privacy Policy.",
        ],
      },
      {
        t: "9. Driver licence",
        p: ["Your driver licence and its indicators are calculated automatically from your sessions. They're training indicators with no official standing in any federation or competition."],
      },
      {
        t: "10. Software and brand",
        p: ["The app's code is published under the FSL-1.1-ALv2 licence. The LapsMate name, logo and visual identity are ours. The cloud service is ours. [TO BE CONFIRMED with the lawyer: copyright holder of the code.]", "The real track layouts on the map come from OpenStreetMap (© OpenStreetMap contributors) and are available under the Open Database License (ODbL) 1.0. The layouts we prepared from it are not ours: they are under the same licence and anyone can download them at /dados/pistas-osm.json. More information at openstreetmap.org/copyright."],
      },
      {
        t: "11. Availability",
        p: ["We do our best to keep the service available, but there may be interruptions (maintenance, faults, or game updates that change the telemetry). We don't control the games or what they publish."],
      },
      {
        t: "12. Liability",
        p: ["To the extent the law allows, we're not liable for race results, lost points or ratings in games, penalties from third parties or indirect losses. Nothing in these Terms limits your statutory rights as a consumer."],
      },
      {
        t: "13. Closing your account",
        p: [
          "You can delete your account at any time on the website, in My plan → Delete account, or ask us by email at {EMAIL_PRIVACIDADE}. If you have a subscription, it is cancelled straight away, with no further charges and no automatic refund of time already paid for.",
          "We may suspend or close accounts that break these Terms, telling you first where possible.",
        ],
      },
      {
        t: "14. Governing law and disputes",
        p: [
          "These Terms are governed by Portuguese law, without affecting the consumer protection rules of the country where you live.",
          "If there's a consumer dispute, you can use an alternative dispute resolution body: {RAL}.",
          [
            "In Portugal: the Electronic Complaints Book (www.livroreclamacoes.pt) and www.consumidor.gov.pt.",
            "In Spain: the consumer arbitration boards (juntas arbitrales de consumo).",
            "In Brazil: consumidor.gov.br and your state's Procon.",
          ],
        ],
      },
    ],
  },

  privacidade: {
    titulo: "Privacy Policy",
    resumo: "What data we keep, what for, who sees it, for how long and how to use your rights.",
    secoes: [
      { t: "1. Data controller", p: ["{EMPRESA}, tax number {NIF}, {MORADA}. Privacy contact: {EMAIL_PRIVACIDADE}."] },
      {
        t: "2. What data we keep",
        p: [
          [
            "Account: your email (so you can sign in with a link), first name, surname, date of birth (to confirm you're 16; it can't be changed later), public name, language, address (country, street, number, address line 2, postcode, town and region) and the version and date of the Terms and Privacy Policy you accepted. The address is used to confirm you're in a country where the service is available. [TO BE CONFIRMED with the lawyer: purpose of the full address (street and number).]",
            "Invites: your invite code and, if you created your account from another driver's link, who invited you. The invite is recorded when you create your account from that link. The person who invites only sees how many drivers created an account with their link, never who (though if they only sent it to one person, they can work it out).",
            "Closed beta (only if you sign up): the games you chose, the optional sign-up text, the date of your consent, the decision (and until when) and the feedback you send. It's used to choose the beta drivers and improve the product; the legal basis is your consent. Only the Super Admin sees it. If you're not selected or the beta ends, your sign-up is kept until you leave or delete your account. When you leave the beta, your sign-up and feedback are deleted. We also keep a record of each decision (your public name, the decision and the date), so we know who gave access to the paid features; it's deleted with your account. We never use your feedback publicly without asking for a separate permission. [TO BE CONFIRMED with the lawyer: legal basis and retention for the beta and feedback.]",
            "LapsMate review (only if you review us; we ask 30 days after your first uploaded session): the stars, the optional comment, your improvement numbers calculated from your laps (game, track, car, conditions, your best lap in the first week and your best ever), the dates, whether you agreed to show it on the website and the date of that permission, and whether our team published it or not (with the date). We also keep when you choose \"Not now\" and how many times. The average of all reviews is published, without names. If you withdraw your permission, the review leaves the website straight away; it is deleted with your account. [TO BE CONFIRMED with the lawyer: retention periods and information about reviews.]",
            "Sessions sent by the app, if you link your account: game, track, car, session type and conditions; for each lap, the times, sectors, whether it's valid, mini-sectors and racing line; one file per lap with distance, time, speed, throttle, brake, steering and gear; per-corner measurements; the car setup; and a session summary (kilometres, incidents, contacts, off-tracks, crashes, penalties, deleted laps and number of opponents).",
            "Highlight clips (only if you turn them on in the app; they are off by default): short videos (about 15 to 20 seconds, 720p, no sound) of the game window only, recorded when the telemetry detects a good moment (personal-best lap, best corner), with the type of moment, the length, the size, the date and whether it is a favourite. Never your whole screen, other windows or sound. They stay on your PC first; with the app linked to your account, after the session they go to your private cloud storage and are removed from the PC. Only you can see them (not even your teammates); sharing does not exist yet. [A CONFIRMAR com o jurista: legal basis and information about images of other drivers shown in the game.]",
            "Engineer preferences (when and how it talks) and the PCs linked to your account (approximate country, app version and date).",
            "Debrief: the messages you write to your engineer, its replies and the decisions agreed.",
            "Requests for a new language: the language, country and any comment you leave.",
            "Calculated from your sessions: your driver licence and points history, progress, challenges and dashboard notifications. Also setup ratings and copies in the library and generated voice usage (characters per day, to measure costs).",
            "App error reports: a random PC identifier, the app and system version, the type and message of the error, any description you write and the technical log of the last few minutes, cleaned of personal data before sending. They're sent automatically; there isn't an option to turn them off yet (if you don't want to send them, write to us).",
            "Abuse protection: to limit requests, we use your IP address and email only as an irreversible code (a hash with a secret key and the day's date), deleted within 3 days. Our providers (Supabase, Vercel, Cloudflare) record IP addresses in their technical logs for [PERIOD TO BE CONFIRMED].",
          ],
          "We don't record your voice. We don't have passwords. Payments are handled by Stripe (see above): we never see or store your card details. Advertising and measurement pixels only with your consent (see the Cookie Policy).",
        ],
      },
      {
        t: "3. What we use it for and our legal basis",
        p: [
          [
            "Providing the service (account, session analysis, engineer voice, debrief, licence, team, setup library): performance of a contract (GDPR, Art. 6(1)(b); in Brazil, LGPD, Art. 7(V)).",
            "Confirming your age and country: performance of a contract and compliance with legal obligations.",
            "Security, abuse prevention and fixing app errors: legitimate interests (GDPR, Art. 6(1)(f); in Brazil, LGPD, Art. 7(IX)).",
            "Publishing your review on the website: your consent, given separately, which you can withdraw at any time (GDPR, Art. 6(1)(a); in Brazil, LGPD, Art. 7(I)). Without it, your review only counts towards the average.",
          ],
          "We don't do personalised advertising and we don't sell data.",
        ],
      },
      {
        t: "4. Who sees your data",
        p: [
          [
            "You.",
            "Team mates: while you're in the same team, they see your public name and the sessions, laps, telemetry, corners and progress you've done since you've been together. Never your real name.",
            "Signed-in users: the laps you open for study (the track, the car, the conditions, the time and that lap's telemetry: speed, pedals, steering and gears), with your public name; never the setup, the fuel, flashbacks or your other laps. You can close them at any time.",
            "Anyone, even without an account: the setups you share in the library (the setup values, game, car, track, conditions, temperature, type, lap time, ratings and copies, with your public name) and, if you make your licence public, your public name, level, points and indicators. On your public page and in the leaderboards, only what you switch on under \"Public page\" (everything is off by default): your best and/or latest lap at each track, with the conditions, the dates, your licence and your country. On the reviews page, only if you agree to it separately and after our team reads it: your public name, the stars, the comment, your improvement numbers (track, conditions and the two times) and the month of your permission. Search engines may keep copies for a while after the review leaves the website.",
            "Our admin team, only as needed to run the service, with mandatory two-step verification.",
          ],
          "Service providers that process data on our behalf:",
          [
            "Supabase: database, authentication and sending the sign-in link emails. [TO BE CONFIRMED: email delivery provider, if we move to our own.]",
            "Vercel: website hosting.",
            "Cloudflare (Turnstile): anti-bot check on the sign-in and sign-up pages; it receives technical data from your browser.",
            "komoot (Photon): receives only the postcode and town, to validate addresses in the European Union.",
            "ViaCEP: receives only the CEP, to validate addresses in Brazil.",
            "Anthropic: generates the debrief replies; it receives the session data, decisions from earlier debriefs at the same track, the status of your training programmes (with dates) and the conversation, without your name or email.",
            "ElevenLabs: generates the engineer's voice (on paid plans); it receives only the text to be spoken.",
            "Stripe: handles subscription payments (for now in test mode only, with no charges); it receives your email, country and what you enter at checkout (name, billing address, card and your tax number, if you enter one). We never see your card number: we only keep the plan, its status, the dates and Stripe's identifiers.",
            "Meta Platforms Ireland, Google Ireland and TikTok Technology Limited: those that are enabled receive, only if you accept the pixels in the cookie banner, the address of the public page visited, technical browser data and your IP address, so we can measure our ads (see the Cookie Policy). Off by default. [TO BE CONFIRMED with the lawyer: joint controllership and transfers outside the EU.]",
            "Your browser's provider (for example, Google in Chrome), if you use the microphone in the debrief: your browser turns your voice into text and may send it to its provider. We only receive the text you choose to send.",
          ],
          "Some of these providers may process data outside the European Economic Area; in those cases the safeguards set out in the GDPR apply (adequacy decisions or standard contractual clauses). [TO BE CONFIRMED: data processing agreement and safeguards for each provider.]",
        ],
      },
      {
        t: "5. How long we keep it",
        p: [
          [
            "Account, sessions and debrief: for as long as your account exists.",
            "Clips: until you delete them or delete your account. When your plan's storage is full, we stop saving new clips and never delete any automatically. [A CONFIRMAR com o jurista: maximum retention period for clips.]",
            "App error reports: 90 days.",
            "Abuse protection codes (hashed IP and email): up to 3 days.",
            "The audio of your engineer's replies is kept without anything that identifies you, so it isn't generated twice; it isn't deleted when you delete your account. [PERIOD TO BE CONFIRMED]",
          ],
          "When you delete your account on the website, we immediately delete the account, your profile, sessions, lap files, clips and the rest of your data; teams you own pass to another member (or are deleted if nobody else is in them). If you ask by email, we do it within one month. We keep only what the law requires: subscription invoices, with Stripe, for the legal period [PERIOD TO BE CONFIRMED with the accountant]. Our provider's backups may still hold the data for [PERIOD TO BE CONFIRMED], without being used.",
        ],
      },
      {
        t: "6. Your rights",
        p: [
          "You have the right of access, rectification, erasure, portability (receiving your data in a common format), restriction and objection. For any of them, write to {EMAIL_PRIVACIDADE}; we reply within one month.",
          "On the website you can already: make your licence public or private, remove shared setups, remove language requests, unlink PCs, watch, download and delete your clips, export your data (in My plan → Export my data), correct your first name, surname, public name and address (in My plan → My profile) and delete your account. To correct your date of birth or change the country of your address, write to us.",
          "You can complain to a data protection authority: in Portugal, the CNPD (www.cnpd.pt); in Spain, the AEPD (www.aepd.es); in another European Union country, your national authority; in Brazil, the ANPD (www.gov.br/anpd).",
        ],
      },
      {
        t: "7. Security",
        p: ["Encrypted connections, password-free sign-in (link by email), mandatory two-step verification for admins, and database rules that stop each account from seeing other accounts' data, except as described in section 4."],
      },
      { t: "8. Children", p: ["The service is only for people aged 16 or over. We ask for your date of birth when you sign up and don't allow accounts under 16."] },
      { t: "9. Changes", p: ["If we change this policy in an important way, we'll tell you on the website or by email before the change takes effect."] },
    ],
  },

  cookies: {
    titulo: "Cookie Policy",
    resumo: "The cookies and storage the website uses. The necessary ones always work; advertising and measurement pixels only with your consent.",
    secoes: [
      {
        t: "1. What we use",
        p: [
          "These cookies and this storage are needed for the website to work, so they don't need your consent:",
          [
            "Session (\"sb-…\" cookies): keep you signed in after you sign in. They last until you sign out or, at most, 400 days.",
            "Language (\"lapsmate-lingua\"): remembers the language of the last page you opened. Lasts 1 year.",
            "Theme (\"lapsmate-tema\"): remembers whether you chose the light or dark theme. Lasts 1 year.",
            "Browser local storage: remembers whether you collapsed the dashboard sidebar and whether you turned on \"read aloud\" in the debrief. It stays in your browser until you clear it.",
            "Cloudflare Turnstile: on the sign-in and sign-up pages, Cloudflare's anti-bot check may use cookies or technical browser data to tell people from automated programs.",
            "Pixel choice (\"lapsmate-consentimento\"): remembers whether you accepted or declined the pixels in section 2. It also records which pixels were enabled when you accepted. Lasts 6 months; after that, or if we enable a new pixel, we ask again.",
          ],
        ],
      },
      {
        t: "2. Advertising and measurement pixels (only with consent)",
        p: [
          "They're off by default and only load if you accept in the banner, which shows \"Accept\" and \"Decline\" with equal weight. Even when accepted, they only count visits on public pages (home page, sign-up and legal texts), never on your account pages. You can change your choice at any time on this page; if you decline, they stop straight away and we delete their cookies on this website. [TO BE CONFIRMED with the lawyer: a single choice for advertising and measurement instead of one per purpose.]",
          [
            "Meta pixel (Meta Platforms Ireland), if enabled: measures visits that come from our ads on Facebook and Instagram. Cookies \"_fbp\" and \"_fbc\" (up to 90 days).",
            "Google tag (Google Ireland), if enabled: measures visits that come from our Google ads and counts page visits. Cookies \"_ga\" and \"_ga_…\" (up to 2 years) and \"_gcl_…\" (up to 90 days).",
            "TikTok pixel (TikTok Technology Limited, Ireland), if enabled: measures visits that come from our TikTok ads. Cookies \"_ttp\", \"_tt_enable_cookie\" and \"ttcsid…\" (up to 13 months [TO BE CONFIRMED]) and browser local storage.",
            "What they receive: the address of the public page visited (Google without parameters; Meta and TikTok read the full address), technical browser data and your IP address, which they also process under their own policies. We don't send them your email or account data. [TO BE CONFIRMED with the lawyer: cookie lifetimes and transfers outside the EU.]",
          ],
        ],
      },
      {
        t: "3. How to control them",
        p: ["You can delete cookies and local storage in your browser settings. If you delete the session cookies, you'll have to sign in again."],
      },
    ],
  },
};
