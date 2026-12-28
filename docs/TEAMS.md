# RAGIS for a team

One computer acts as the server and each person signs in from their browser with their own account. Each study is a **project** with its
own folder and its own database: nothing in one can be seen from another. Personal mode does not change: this server is separate and does
not touch your library.

*En español: [EQUIPOS.md](EQUIPOS.md).*

## Setting it up

1. **Install it.** Run `sh instalar.sh` and choose *Server for a team*. It asks how people get in, who administers it and when it starts,
   and ends by showing an address for the administrator to set a password in the browser. Step by step in
   [INSTALL.md](INSTALL.md#a-server-for-a-team).
2. **How people reach it.** From the same computer, nothing else is needed. Everyone else needs HTTPS, because without encryption passwords
   would travel in the clear; RAGIS refuses to listen outside without a certificate. There are two ways:

   - **Behind a proxy that already has HTTPS** (Caddy, nginx, Tailscale Serve). This is the simplest. The installer leaves an example for
     Caddy and another for nginx, with your details, in the `servicio/` folder.
   - **With your institution's certificate:** two PEM files, the certificate and the key.

3. **Add people** (People → Add person) and send each their address through a channel you trust. It works once, for seven days. RAGIS does
   not send email.
4. **Create projects** (All projects → New project) and say who leads each one. That person adds the others.

To start a project from an existing personal library, with the server stopped:

```sh
bin/rust-ragis equipos traer /path/to/other/ragis "Meaning in life and retirement" ana@university.edu
```

The copy includes documents, their files, notes, matrices and the index. It does not include the other installation's keys or folders, and
the original is not touched.

### Starting it automatically

The installer starts it with your account, when you log in, or with the computer. For the second it writes `servicio/con-sudo.sh`: read it
and run it yourself. On Linux it creates a system account just for RAGIS; on macOS it uses yours, unless you name another. Whoever can read
that folder can read every project.

### Without the installer

Your choices are in `equipos/servidor.json`. Change them by running the installer again or, with the server stopped, by hand:

```sh
bin/rust-ragis equipos activar ana@university.edu "Ana Pérez"       # the first time
bin/rust-ragis equipos configurar --nombre ragis.university.edu --proxy 127.0.0.1
bin/rust-ragis equipos configurar --ayuda                           # everything else (in Spanish)
bin/rust-ragis equipos servir
bin/rust-ragis equipos invitar ana@university.edu                   # another address to set a password
```

`proxy` is the IP address of the program in front; with none, `no`. It tells RAGIS where each person signs in from: if there is a proxy and
you do not say so, everyone seems to come from the same address. RAGIS reads the last value of `X-Forwarded-For`, so the proxy must set it:
Caddy and Tailscale Serve already do; in nginx, `proxy_set_header X-Forwarded-For $remote_addr;`.

## Who can do what

Everyone in a project sees the library and what has been done in it. Everything else is one of nine permissions. The role only sets the
starting ones; you then change them one by one in **Settings → People**.

| Permission | What it allows | Lead | Co-lead | Researcher | Adviser | Review | Assistant |
|---|---|:-:|:-:|:-:|:-:|:-:|:-:|
| Library | Add, correct and remove papers, and search scientific databases | ● | ● | ● | | | ● |
| Literature analysis | Excerpts, codes, notes, matrices, scales, meta-analysis and maps | ● | ● | ● | ● | | |
| Systematic review | Screen, judge risk of bias and resolve disagreements | ● | ● | ● | | ● | ● |
| Writing | The plan, drafts and responses to reviewers | ● | ● | ● | | | |
| Study data | Participants' tables and interviews | ● | ● | ● | | | |
| AI models | Ask the library and request proposals from the model | ● | ● | ● | ● | | |
| Take files out | Download reports, tables, references and packages | ● | ● | ● | | | |
| Project settings | Model, keys, backups and audit record | ● | ● | | | | |
| People | Add people and change their permissions | ● | | | | | |

- Nobody can give a permission they do not have, or change their own.
- Removing someone takes effect on their next request. What they did stays, with their name.
- **Participants' interviews and tables** do not appear in any screen, search or answer for people without “Study data”. Every request checks this, and
  so does the database itself. Summaries or
  chapters that someone writes from them are visible to the whole project, and so are the analyses linked to “My research”.
- **“Study data” is also needed** to download a backup and to read what the AI received, because the interviews are in there.
- **Other people's tasks** appear without their name or result if you do not have “Study data”. Only the person who started a task, or
  whoever manages the project settings, can stop it.
- **When two people screen, the server hides what the other one decided.** See how below.
- **Other people's emails and permissions** are visible only to people with “People”. Everyone else sees names and roles, and their own.
- **Two accounts cannot share a name**, because decisions and the audit record carry it.
- **Administering the server does not give access to projects.** An administrator can add themselves to one, and it is logged.

### Blind screening

In a new review, screening and risk of bias are blind. It does not depend on anyone agreeing not to look:

- **You see that someone else has already decided a record, and who, but not what they decided or why.** This holds for every screen and
  download.
- **You see it when you finish your own:** every record at title and abstract; then every record that reaches full text; and for risk of
  bias, study by study.
- **From then on you cannot change your decision on your own:** it is agreed under “Second person”, which keeps what each person said.
- **Nobody decides over someone else.** If two people decide the same record at once, the one who arrives later is kept as second.
- **Until you finish, the PRISMA diagram numbers are only yours.** Everyone's totals would let you work out each decision.
- **If you add the included records to the library while someone is still screening, RAGIS tells you first:** the whole project sees them there.
- **Whoever has “Project settings” can open the decisions**, from the notice or from “More”. It is logged. They can also read them in the
  audit record and in the backups: if they are going to screen, they should not open those before finishing.
- **Coding an interview blind** works the same way: whoever codes it does not see that interview's excerpts, memos, ideas or cells, nor change
  them, until the comparison. If they give up halfway, they see the other person's work and cannot start again.
  In the meantime they cannot download backups, the reproducible package or the full AI record, because those contain everything; they cannot
  delete or merge codes, and variables taken from the codes show up empty in Analysis. Anything downloaded before starting cannot be recalled.

Reviews in a library brought in with `equipos traer` start with their decisions open and under the name of the person who brings it; blind
them under “More → Screen blind”.

What opens folders on the computer in personal mode does not exist here: importing a folder, reading your Zotero, following a file while
you write, writing to Obsidian or installing Python. Files are uploaded from the browser.

## When two people change the same thing

If someone else changed something after you opened it, RAGIS tells you who and how long ago when you save, and saves nothing until you
choose “Save mine” or “Don't save”. If you do not save, a long text can be copied from the notice itself. Two different cells of a matrix,
or the notes and the tags of a paper, do not clash.

- What each person decides when screening or judging risk of bias is left out: a notice would say that the other person already decided.
- It covers corrections. Adding, deleting or filling in with the model does not ask.
- Changes are remembered in memory: restarting the server forgets earlier ones.
- It is not writing at the same time in the same text, as in an online document.

## What is written down

- **In each project**, the audit record says who made each change and when.
- **On the server**, the log says who signed in, which sign-ins were refused (up to 20 different emails per address every ten
  minutes) and what changed in people, roles and projects. It also says
  when someone took a backup or the reproducible package.
- **“Attempt without permission”** says who asked for something that is not theirs to do, and what. The same person and the same thing,
  once every ten minutes. It is not always ill intent: following a link to a screen that person cannot open is enough.

Each entry carries the fingerprint of the previous one, so a change made by hand shows. It does not stop someone who controls the computer
from rebuilding the whole file: for that, keep the seal somewhere else from time to time.

## Backups, passwords and checks

- Each project makes its own backups, as in personal mode. The people database is copied once a day and the last 14 are kept, in
  `equipos/respaldos/`. Everything is in `equipos/`: copy that folder to another encrypted disk.
- **To go back to a copy of the people database**, stop the server, set aside `equipos/equipos.sqlite` and, if present,
  `equipos.sqlite-wal` and `equipos.sqlite-shm`; copy the one you choose as `equipos/equipos.sqlite` and start again. Projects do not change.
  The people, permissions and passwords of that day come back: check that nobody regains access you had taken away.
- **While a project's backup is being restored, anything another person saves waits** a few seconds and ends up in the restored database. If
  something long is being saved, RAGIS says so and restores nothing until it finishes.
- **Changing your password, resetting it or closing an account cancels that person's browser-extension keys** in every project.
- Anyone who forgets their password needs a new invitation: **People → Reset password**. If they are the only administrator, run
  `rust-ragis equipos invitar <email>` on the server.
- Five wrong passwords close that email for ten minutes **from that address**: someone trying from their computer does not lock you out of
  yours. This also applies to the current password when changing it. After 50 failures in an hour, from anywhere, the email is closed to everyone until the hour is over; people already signed in stay
  in, and a new invitation opens it sooner. Behind an undeclared proxy, or on a network that goes out through a single address, everyone
  counts as the same. The address of each failure is deleted within a day or two, although the daily copy of the database may hold it.
- A session closes after 12 hours without use and, in any case, after 7 days.
- **Server** in the menu (or `rust-ragis equipos comprobar`) checks the connection, the encryption of the disk holding the folder, file
  permissions and the log.

## What it does not do

- **There is no two-step verification and no sign-in with your university account.** If your committee requires them, add them in the proxy.
- Files are **not encrypted by RAGIS**: encrypt the disk (FileVault, LUKS). Whoever administers the computer can read them.
- There is **one model for everyone**: questions wait their turn. With a local model, several people asking at once will notice.
- The security tests are the project's own (`tests/equipos.rs`, `tests/convivencia.rs`). **Nobody outside has audited it**, and it does not
  replace review by your ethics committee or data protection office.
- **Uploaded files are not scanned for malware.** A file built to take up too much is rejected.
