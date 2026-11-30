# DND-HUD-manager — Rapport de cadrage (brainstorming)

> Date : 2026-11-30 · Dépôt cible : https://github.com/Hihthei/DND-HUD-manager
> Statut : **v1 en cours — jalons M1 (fondations), M2 (calques, zones, brouillard) M3 (règle, dessins, gabarits, ping) et M4 (fiches, initiative, pastilles, états, jets contre la mort) implémentés.** Conception : [`docs/superpowers/specs/2026-11-30-dnd-hud-manager-design.md`](docs/superpowers/specs/2026-11-30-dnd-hud-manager-design.md).
>
> Lancer : `cargo run -- <dossier_de_campagne>` (créé s'il n'existe pas ; sans argument : campagne en mémoire, puis « Enregistrer sous… »). Tests : `cargo test`.

---

## 1. Intention

Un outil de MJ **100 % local, écrit en Rust, sans Godot**, facilement exportable (un exécutable Windows / Linux / macOS), pour **préparer** puis **faire jouer** des campagnes D&D.

Modèle mental : *« Godot permet de créer le jeu, mais quand on le lance on passe en état joueur »*, combiné à **PowerPoint en mode présentateur / OBS Studio** :

- **Mode Préparation (édition)** : monter la campagne à l'avance (cartes, échelle, calques, notes de coffres, PNJ, monstres, fiches…).
- **Mode Session (jeu)** : deux fenêtres
  - **Régie** (PC portable du MJ) : voit tout, pilote tout, **et peut toujours tout éditer** (imprévus : ajouter/retirer ennemis, décor, retoucher la carte).
  - **Écran joueurs** (plein écran sur l'écran étendu : vidéoprojecteur au mur ou moniteur secondaire) : n'affiche que ce que le MJ publie. Les joueurs découvrent.

Tout doit être **paramétrable** (échelle, seuils, unités…).

## 2. Décisions prises (validées par le MJ)

### 2.1 Scènes (façon diapositives)
- Une session = **suite de scènes** que le MJ fait défiler.
  - **Scène image** : taverne, portrait de PNJ, ambiance.
  - **Scène carte** : carte + **calques** façon Photoshop (fond, solide, brouillard, ennemis, jetons joueurs, notes MJ…), chacun visible ou non pour les joueurs.
- La régie montre la scène **en direct** et un **aperçu de la suivante** (mode présentateur).

```
┌─ RÉGIE (portable) ─────────────────────┬─ ÉCRAN JOUEURS ─┐
│ [Scènes]  Taverne > PNJ > Donjon 1 >…  │                 │
│ ┌ En direct ────┐ ┌ Suivante ──┐       │   (scène en     │
│ │ carte+calques │ │ aperçu     │       │    direct, sans │
│ └───────────────┘ └────────────┘       │    infos MJ)    │
│ Calques ☑fond ☑brouillard ☐ennemis     │                 │
│ Initiative / PV / outils (règle, zone) │                 │
└────────────────────────────────────────┴─────────────────┘
```

### 2.2 Règle « mode Studio OBS » (anti-fuite)
- Ce qui est **déjà visible** se met à jour **immédiatement** chez les joueurs (déplacement de jeton, dessins de zone…).
- Tout ce qui est **ajouté en session naît masqué** (ennemi, objet, décor) jusqu'à révélation explicite → embuscades et changements de terrain invisibles.

### 2.3 Carte, échelle, outils
- **Mise à l'échelle entièrement paramétrable** par carte (px par case, mètres par case ; défaut 1 m demandé par le MJ — note : en 5e une case = 5 ft = 1,5 m).
- **Grille automatique** superposée selon l'échelle.
- **Règle de mesure**.
- **Dessin à chaud** : main levée + gabarits (cercle de rayon X m pour boule de feu, etc.).
- **Jetons déplacés par le MJ en glisser-déposer** (les joueurs annoncent leurs actions). Accroche à la case.

### 2.4 Brouillard de guerre
- **v1 : brouillard manuel.** Zones de salle dessinées en préparation, révélées d'un clic en session ; pinceau pour l'imprévu ; ce qui est révélé reste révélé.
- **v2 : vision automatique.** Portée de vision par personnage + propriété **« bloque la vue » (collider)** sur un calque (ex. calque « solide » peint au pinceau sur le fond). Recalcul **uniquement au dépôt d'un jeton** (raycast depuis le jeton contre le masque solide). Option ultérieure : murs vectoriels / portes. Le format de données v1 prévoit déjà cette propriété de calque et la vision des personnages.

### 2.5 Zones de salle (concept unique, 3 usages)
- Brouillard (zone à révéler), notes de fouille, et (v3) déclencheur de perception.

### 2.6 Notes MJ (coffres, fouilles)
- **Aide-mémoire MJ uniquement**, jamais visibles des joueurs. Le MJ lit à voix haute.
- Attachées à un **objet** (« ce coffre contient… ») ou à une **zone** (liste de trouvailles possibles).
- **v3 : perception passive.** Une note de zone peut porter un DD optionnel ; quand un jeton entre dans la zone, la régie signale discrètement qui remarque quelque chose. Paramétrable : score passif fixe (10 + mod, règle 5e) ou jet caché.

### 2.7 Fiches personnages & inventaire (régie)
- Le MJ gère **fiches et inventaires des joueurs** depuis la régie (vérifier une stat, ajouter/retirer un objet).
- Proposition (à confirmer dans le design) : fiche **structure D&D 5e (2024)** fixe + champs libres. Pas d'éditeur de fiches générique en v1 (celui d'Open-VTT ≈ 1 300 lignes).

### 2.8 Combat
- Les joueurs voient : **la carte + l'ordre d'initiative** + **pastille d'état** par créature (joueurs compris), **jamais de PV chiffrés**.

  | Couleur | État | Règle |
  |---|---|---|
  | 🟢 vert | bonne santé | 75 % – 100 % |
  | 🟠 orange | blessé | 25 % – < 75 % |
  | 🔴 rouge | grièvement blessé | > 0 % – < 25 % |
  | ⚫ gris | au sol | 0 PV |
  | ⬛ noir | mort | **manuel** |

  Seuils paramétrables. Limites proposées : 75 % pile = vert, 25 % pile = orange.
- **Jets de sauvegarde contre la mort** affichés.
- **Initiative saisie à la main** par le MJ (il lance ses dés). Fiches de monstres remplies par le MJ.

### 2.9 Fonctions de régie retenues en v1
1. **Annuler (Ctrl+Z) + sauvegarde automatique** (aucune perte en session).
2. **Bouton « écran noir »** et **« figer l'écran joueurs »** (préparer en coulisse).
3. **Pointeur / ping** visible sur l'écran joueurs.
4. **États sur les jetons** (à terre, empoigné, aveuglé, concentration…), visibles ou non pour les joueurs.
5. **Compteur de rounds + durée des effets** (décompte automatique à chaque tour).

### 2.10 Stockage (proposition, non contestée)
- Dossier de campagne lisible sur disque : **JSON + images**. Sauvegardable, versionnable (git), éditable à la main.

## 3. Feuille de route

| Version | Contenu |
|---|---|
| **v1** | Préparation + Session (régie / écran joueurs), scènes image & carte, calques, mode Studio (masqué par défaut), échelle + grille auto, règle, dessins/gabarits, jetons drag & drop, brouillard manuel par zones, notes MJ, fiches + inventaires, initiative manuelle, pastilles d'état, jets contre la mort, états, rounds/durées, undo + autosave, écran noir/figer, ping |
| **v2** | Vision automatique (portée + calque collider), initiative automatique, jets cachés MJ |
| **v3** | Perception passive (DD sur zones) |
| **Plus tard** | Lien ressources officielles D&D 5.5e (règles, monstres, classes) — piste légale : **SRD 5.2 sous CC-BY-4.0** ; données de jeu dans un format séparé importable dès la v1. Version web (egui compile en WASM). Calibration physique pour jeu à plat avec figurines (non prioritaire : on peut masquer les jetons joueurs). |

**Hors périmètre** : réseau multi-postes (Open-VTT), éditeur de fiches générique, système d'inventaire de conteneurs sur la carte, macros/chat.

## 4. Sources analysées (dans ce dossier)

Les deux sont sous **licence MIT** → logique réutilisable avec attribution.

### Open-VTT (`Open-VTT/`, Godot 4.2, ~12 000 lignes GDScript)
À reprendre **en concept** (réécriture Rust) :
- Calques façon logiciel d'image — `Godot/scripts/Layers.gd`, `layer_tree.gd`
- Formes / zones d'effet (cercle, arc, ellipse, polygone) — `Godot/components/Custom*.gd`, `Godot/scripts/draw.gd` (2 646 lignes : sélection, poignées, création, sérialisation)
- Ordre de tour — `Godot/scripts/turn_order.gd`
- Grille (`grid_size` en px, couleur, épaisseur) et sérialisation carte — `Godot/resources/Map_res.gd`
- Lumières / occulteurs / FOV — `draw.gd` (`create_or_enable_light`, `create_or_enable_shadow`) → référence pour la v2
- Fiches — `Godot/resources/character.gd`, `scripts/character_sheet.gd`

Différences : Open-VTT est **multi-postes en réseau** (TCP/IP) ; ici **une machine, deux fenêtres**. Ses sauvegardes sont en binaire Godot (`store_var`) → pas de migration directe des cartes existantes.

### Adventurer HUD (`adventurer-hud-src/`, module Foundry VTT, ~24 000 lignes JS)
Fortement lié au modèle de données Foundry / dnd5e → **on porte les idées, pas le code** :
- Panneau MJ : liste des créatures, initiative, tours — `scripts/hud/` (`createCombatRenderer`, `combatTurnState`)
- Saisie des PV « −7 / +3 » — `createHpDialogController`, `resolveHpInput`
- Barre et couleur de santé — `renderHealthBar`, `healthColor`
- Jets contre la mort — `renderDeathSaveControl`
- Visibilité des effets par rôle — `effectVisibilityKey`
- Données 5e (acteurs, ressources, sorts) — `scripts/dnd5e/`
- Guides : `docs/gm-guide.md`, `docs/player-guide.md`

## 5. Approche technique

Trois options considérées (cœur commun en Rust : modèle de campagne + persistance) :

| | Approche | Pour | Contre |
|---|---|---|---|
| **A ✅ choisie** | **Rust natif pur : egui / eframe** (multi-fenêtres natives) | Un langage, **un exécutable**, état partagé en mémoire entre régie et écran joueurs (synchro instantanée), compile aussi en WASM (piste web) | Look « outil » (Blender/OBS), formulaires riches un peu plus de travail |
| B | Tauri : cœur Rust + UI HTML/TS | UI riche facile, web quasi gratuit | Deux langages, synchro par messages, WebKitGTK lent sur grandes cartes |
| C | Bevy (moteur de jeu Rust) | Rendu 2D / vision excellents | UI de formulaires faible (egui greffé quand même), compilations lourdes, API instable |

**Choix : A.** Respecte Rust + pas de dépendance lourde + export facile + porte web ouverte ; le modèle « deux fenêtres, un état » colle à « régie + sortie ».

## 6. Spike (jetable) — `spikes/egui-two-windows/`

Objectif : vérifier qu'egui tient le modèle régie + écran joueurs.

- **egui/eframe 0.37**, Rust 1.100.
- Contenu : carte procédurale, grille auto (px/case et m/case réglables), 3 jetons en glisser-déposer avec accroche à la case, un gobelin « embuscade » masqué (visible en transparence côté régie, absent côté joueurs), écran noir, figer l'écran joueurs, plein écran joueurs sur l'écran n° X.
- API clé trouvée : `ctx.show_viewport_immediate(...)` pour la 2ᵉ fenêtre (même état, rendu filtré) ; `ViewportBuilder::with_monitor(index).with_fullscreen(true)` = plein écran borderless sur un moniteur donné (X11 + Wayland d'après la doc egui). egui **n'expose pas la liste des moniteurs** → index saisi à la main dans le spike (à résoudre dans le vrai produit, ex. via winit).
- **État vérifié** : compile sans avertissement ; lancé 6 s sans erreur (session Wayland). **Non vérifié visuellement** (pas de capture) ni sur un vrai 2ᵉ écran (aucun branché).

Lancer :
```bash
cd spikes/egui-two-windows && cargo run
```
À tester : déplacer un jeton sur la régie → il bouge dans « Écran joueurs » ; décocher « masquer Gobelin » → il apparaît ; écran noir ; figer puis déplacer (l'écran joueurs ne bouge pas) ; avec un 2ᵉ écran, choisir son n° + « Plein écran joueurs ».

## 7. Questions encore ouvertes (pour le document de conception)

- Fiche 5e (2024) fixe + champs libres : suffisant pour la v1 ?
- Format exact des gabarits de sorts (cercle, cône, ligne, cube — liste 5e) et s'ils sont visibles côté joueurs par défaut.
- Transition entre scènes (coupe sèche vs fondu).
- Choix du moniteur de sortie : sélection par nom dans les réglages.
- Comportement de l'aperçu « scène suivante » quand on édite en direct.

## 8. Arborescence actuelle

```
HUD-DND/
├── README.md                 ← ce rapport
├── Cargo.toml, src/          application (main, model, character, combat, fog, drawing, storage, render, sheet, app)
├── docs/superpowers/specs/   document de conception
├── Open-VTT/                 source de référence (Godot, MIT) — hors dépôt git
├── adventurer-hud-src/       source de référence (Foundry JS, MIT) — hors dépôt git
├── godot-4.2.2/              binaire Godot — hors dépôt git
└── spikes/egui-two-windows/  prototype jetable egui
```
