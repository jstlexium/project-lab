<div align="center">

<img src="docs/banniere.png" alt="Project Lab, tous nos projets dans un seul hub" width="100%">

<br><br>

[![Télécharger](https://img.shields.io/badge/T%C3%A9l%C3%A9charger-A78BFA?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/jstlexium/project-lab/releases/latest/download/ProjectLab-Setup.exe)
[![Discord](https://img.shields.io/badge/Discord-5865F2?style=for-the-badge&logo=discord&logoColor=white)](https://discord.gg/u7thkYxHq4)

</div>

**Project Lab** est le hub qui installe, met à jour et lance nos applications sur PC. Une fois installée, chaque application reste indépendante : tu peux aussi la lancer depuis le menu Démarrer, sans ouvrir le hub.

<img src="docs/hub.png" alt="Le hub ouvert sur la page de Gamarium" width="100%">

## Installation

1. Télécharge [**ProjectLab-Setup.exe**](https://github.com/jstlexium/project-lab/releases/latest/download/ProjectLab-Setup.exe) (Windows 10 ou 11).
2. Lance-le. L'installateur n'est pas signé : si SmartScreen le bloque, clique sur **Informations complémentaires**, puis **Exécuter quand même**.
3. Choisis une application dans le hub et clique sur **Installer**.

Le hub compare chaque fichier téléchargé à son empreinte SHA-256 publiée par GitHub, et refuse un fichier différent.

## Applications

### Track Anything

Stats, parties et boutique Valorant et Fortnite, plus les réglages de ton PC. Existe aussi sur Android et iPhone : [dépôt de Track Anything](https://github.com/jstlexium/track-anything).

<img src="https://raw.githubusercontent.com/jstlexium/track-anything/main/docs/apercu.png" alt="Track Anything sur PC" width="100%">

### Gamarium

Tous tes jeux PC dans un seul launcher : Steam, Epic, Riot, émulateurs et jeux ajoutés à la main. [Page de Gamarium](https://github.com/jstlexium/gamarium) · [versions](https://github.com/jstlexium/project-lab/releases?q=Gamarium&expanded=true).

<img src="https://raw.githubusercontent.com/jstlexium/gamarium/main/docs/bibliotheque.png" alt="La bibliothèque de Gamarium" width="100%">

## Compiler

Rust et Inno Setup 6 sont nécessaires.

```powershell
.\publier.ps1 -App Hub -SansPublier
```

## Licence

[MIT](LICENSE) pour le code du hub. Les affiches et logos de jeux appartiennent à leurs éditeurs.
