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
          "Before they open, these Terms will be updated with prices, renewal, cancellation and your 14-day right of withdrawal, and you'll have to accept them before you pay.",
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
          "You can remove a shared setup or make your licence private at any time.",
        ],
      },
      {
        t: "9. Driver licence",
        p: ["Your driver licence and its indicators are calculated automatically from your sessions. They're training indicators with no official standing in any federation or competition."],
      },
      {
        t: "10. Software and brand",
        p: ["The app's code is published under the FSL-1.1-ALv2 licence. The LapsMate name, logo and visual identity are ours. The cloud service is ours."],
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
          "You can ask us to delete your account at any time by writing to {EMAIL_PRIVACIDADE} (there isn't a button to do it yourself yet).",
          "We may suspend or close accounts that break these Terms, telling you first where possible.",
        ],
      },
      {
        t: "14. Governing law and disputes",
        p: [
          "These Terms are governed by Portuguese law, without affecting the consumer protection rules of the country where you live.",
          "If there's a consumer dispute, you can use an alternative dispute resolution body: {RAL}.",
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
            "Account: your email (so you can sign in with a link), first name, surname, date of birth (to confirm you're 16; it can't be changed later), public name, language and address (country, street, number, address line 2, postcode, town and region). The address is used to confirm you're in a country where the service is available.",
            "Sessions sent by the app, if you connect your account: game, track, car, session type and conditions; for each lap, the times, sectors, whether it's valid, mini-sectors and racing line; one file per lap with distance, time, speed, throttle, brake, steering and gear; per-corner measurements; the car setup; and a session summary (kilometres, incidents, contacts, off-tracks, crashes, penalties, deleted laps and number of opponents).",
            "Engineer preferences (when and how it talks) and the PCs connected to your account (approximate country, app version and date).",
            "Debrief: the messages you write to your engineer, its replies and the decisions agreed.",
            "Requests for a new language: the language, country and any comment you leave.",
            "Calculated from your sessions: your driver licence and points history, progress, challenges and dashboard notifications. Also setup ratings and copies in the library and generated voice usage (characters per day, to measure costs).",
            "App error reports: a random PC identifier, the app and system version, the type and message of the error, any description you write and the technical log of the last few minutes, cleaned of personal data before sending. They're sent automatically; there isn't an option to turn them off yet (if you don't want to send them, write to us).",
            "Abuse protection: to limit requests, we use your IP address and email only as an irreversible code (a hash with a secret key and the day's date), deleted within 2 days. Our providers (Supabase, Vercel, Cloudflare) record IP addresses in their technical logs for [PERIOD TO BE CONFIRMED].",
          ],
          "We don't record your voice. We don't have passwords. We don't process payments or billing details yet. We don't use advertising or analytics cookies (see the Cookie Policy).",
        ],
      },
      {
        t: "3. What we use it for and our legal basis",
        p: [
          [
            "Providing the service (account, session analysis, engineer voice, debrief, licence, team, setup library): performance of a contract (GDPR, Art. 6(1)(b)).",
            "Confirming your age and country: performance of a contract and compliance with legal obligations.",
            "Security, abuse prevention and fixing app errors: legitimate interests (Art. 6(1)(f)).",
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
            "Anyone: the setups you share in the library (with your public name and the lap time) and your licence card, if you make it public.",
            "Our admin team, only as needed to run the service, with mandatory two-factor authentication.",
          ],
          "Service providers that process data on our behalf:",
          [
            "Supabase: database, authentication and sending the sign-in link emails. [TO BE CONFIRMED: email delivery provider, if we move to our own.]",
            "Vercel: website hosting.",
            "Cloudflare (Turnstile): anti-bot check on the sign-in and sign-up pages; it receives technical data from your browser.",
            "komoot (Photon): receives only the postcode and town, to validate addresses in the European Union.",
            "ViaCEP: receives only the CEP, to validate addresses in Brazil.",
            "Anthropic: generates the debrief replies; it receives the session data and the conversation, without your name or email.",
            "ElevenLabs: generates the engineer's voice (on paid plans); it receives only the text to be spoken.",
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
            "App error reports: 90 days.",
            "Abuse protection codes (hashed IP and email): up to 2 days.",
            "The audio of your engineer's replies is kept without anything that identifies you, so it isn't generated twice.",
          ],
          "When you ask us to delete your account, we delete your data within one month, except what the law requires us to keep.",
        ],
      },
      {
        t: "6. Your rights",
        p: [
          "You have the right of access, rectification, erasure, portability (receiving your data in a common format), restriction and objection. For any of them, write to {EMAIL_PRIVACIDADE}; we reply within one month.",
          "On the website you can already: make your licence public or private, remove shared setups, remove language requests and disconnect PCs. Exporting your data, correcting your profile and deleting your account are still done by email.",
          "You can complain to a data protection authority: in Portugal, the CNPD (www.cnpd.pt); in another European Union country, your national authority; in Brazil, the ANPD.",
        ],
      },
      {
        t: "7. Security",
        p: ["Encrypted connections, password-free sign-in (link by email), mandatory two-factor authentication for admins, and database rules that stop each account from seeing other accounts' data."],
      },
      { t: "8. Children", p: ["The service is only for people aged 16 or over. We ask for your date of birth when you sign up and don't allow accounts under 16."] },
      { t: "9. Changes", p: ["If we change this policy in an important way, we'll tell you on the website or by email before the change takes effect."] },
    ],
  },

  cookies: {
    titulo: "Cookie Policy",
    resumo: "The cookies and storage the website uses. Only the necessary ones: no advertising or analytics.",
    secoes: [
      {
        t: "1. What we use",
        p: [
          "The website only uses cookies and storage it needs to work. That's why we don't ask for consent or show a cookie banner.",
          [
            "Session (\"sb-…\" cookies): keep you signed in after you sign in. They last until you sign out or, at most, 400 days.",
            "Language (\"lapsmate-lingua\"): remembers the language you chose. Lasts 1 year.",
            "Theme (\"lapsmate-tema\"): remembers whether you chose the light or dark theme. Lasts 1 year.",
            "Browser local storage: remembers whether you collapsed the dashboard sidebar and whether you turned on \"read aloud\" in the debrief. It stays in your browser until you clear it.",
            "Cloudflare Turnstile: on the sign-in and sign-up pages, Cloudflare's anti-bot check may use cookies or technical browser data to tell people from automated programs.",
          ],
        ],
      },
      {
        t: "2. What we don't use",
        p: ["We don't use advertising cookies, social media pixels or analytics tools. If we ever do, we'll first show a banner so you can accept or decline, and update this policy."],
      },
      {
        t: "3. How to control them",
        p: ["You can delete cookies and local storage in your browser settings. If you delete the session cookies, you'll have to sign in again."],
      },
    ],
  },
};
