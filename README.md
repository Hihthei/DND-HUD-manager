# DND-HUD-manager — Rapport de cadrage (brainstorming)

> Date : 2026-11-30 · Dépôt cible : https://github.com/Hihthei/DND-HUD-manager
> Statut : **v1 terminée (jalons M1 à M5).** Conception : [`docs/superpowers/specs/2026-11-30-dnd-hud-manager-design.md`](docs/superpowers/specs/2026-11-30-dnd-hud-manager-design.md).
>
> Lancer : `cargo run -- <dossier_de_campagne>` (créé s'il n'existe pas ; sans argument : campagne en mémoire, puis « Enregistrer sous… »). Tests : `cargo test`.
>
> Publier une version (exécutables Windows / Linux / macOS dans les releases GitHub) : `git tag v1.0.0 && git push origin v1.0.0`. Dernière version : [v1.0.0](https://github.com/Hihthei/DND-HUD-manager/releases/tag/v1.0.0).
>
> Voir aussi : [§ 9 Écarts par rapport au plan d'origine](#9-écarts-par-rapport-au-plan-dorigine) · [§ 10 Suite : v2](#10-suite--v2) · [§ 11 Maintenance](#11-maintenance--nodejs-20-déprécié-dans-github-actions)

> [!WARNING]
> **Node.js 20 est déprécié sur GitHub Actions.** Les actions `actions/checkout@v4` et `actions/upload-artifact@v4` de nos workflows tournent encore sur Node.js 20 ; GitHub les force déjà sur Node.js 24 (avertissement à chaque exécution). À mettre à jour avant l'arrêt définitif — détails au [§ 11](#11-maintenance--nodejs-20-déprécié-dans-github-actions).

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

## 7. Questions encore ouvertes (pour le document de conception) — *tranchées, voir § 9*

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
├── .github/workflows/        CI (tests 3 OS) et release (exécutables sur tag v*)
├── docs/superpowers/specs/   document de conception
├── assets/                   ressources graphiques du jeu (à trier, à intégrer en v2 — § 10.0)
├── Open-VTT/                 source de référence (Godot, MIT) — hors dépôt git
├── adventurer-hud-src/       source de référence (Foundry JS, MIT) — hors dépôt git
├── godot-4.2.2/              binaire Godot — hors dépôt git
└── spikes/egui-two-windows/  prototype jetable egui
```

## 9. Écarts par rapport au plan d'origine

Ce qui a été livré en v1 diffère du cadrage ci-dessus sur les points suivants. Le détail de chaque décision est dans le [document de conception](docs/superpowers/specs/2026-11-30-dnd-hud-manager-design.md) (§ 5 à 10).

### 9.1 Changements de comportement

| Sujet | Plan d'origine | Livré en v1 | Pourquoi |
|---|---|---|---|
| Édition en session | La régie « peut toujours tout éditer » | En session, la régie édite **la scène en direct** ; cliquer une autre scène l'envoie aux joueurs. Pour préparer une autre scène sans la montrer : **figer** l'écran joueurs d'abord. | Un seul état « scène sélectionnée = scène en direct », plus simple et sans risque de confusion. |
| Règle « ajouté en session = masqué » (§ 2.2) | Tout ajout naît masqué | Vrai pour **jetons, calques, jetons dupliqués**. Exceptions : **dessins / gabarits visibles par défaut** (ce sont des « dessins de zone », mis à jour en direct) ; **zones de salle** toujours non dévoilées. | Un gabarit de sort sert à montrer la zone aux joueurs. |
| Règle de mesure | Non précisé | **Masquée chez les joueurs par défaut**, case « Visible des joueurs » (et réglage par défaut). | Mesurer vers un ennemi masqué trahirait sa position. |
| Brouillard « ce qui est révélé reste révélé » (§ 2.4) | Révélation définitive | Le MJ peut **recouvrir** une zone (re-clic) ou tout recouvrir ; le pinceau ne fait que dévoiler. | Corriger une erreur en direct ; Ctrl+Z reste disponible. |
| Choix du moniteur (§ 7) | Sélection **par nom** | Sélection **par numéro** (écran n° 0, 1…). | egui n'expose pas la liste des écrans. |
| Unité de distance (§ 2.3) | Mètres, défaut 1 m / case | **Mètres ou pieds** au choix (réglage), défaut 1 m / case. Le champ JSON garde son nom `meters_per_cell`. | « Tout paramétrable » ; compatibilité des fichiers. |
| Gabarits (§ 7) | Cercle, cône, ligne, cube | Idem, **tailles arrondies à la case** ; un gabarit tracé **ne se déplace pas** (le supprimer et le redessiner). | Les sorts se comptent en cases ; simplicité. |
| Écran joueurs | Non précisé | Affiche toujours **la carte entière** (pas de zoom ni de suivi). Le zoom n'existe que côté régie. | Suffisant pour les cartes de taille courante. |
| Initiative côté joueurs (§ 2.8) | Ordre d'initiative affiché | Une créature n'y figure que si **l'un de ses jetons leur est visible** ; si toutes sont masquées, **l'encadré n'apparaît pas**. | Une embuscade ne doit pas se trahir. |
| Figer l'écran joueurs (§ 2.9) | Fige l'affichage | Fige aussi **fiches et initiative** ; règle et ping ne passent pas. | Préparer en coulisses sans fuite. |
| Jets contre la mort (§ 2.8) | Affichés | Affichés, et **un échec est ajouté automatiquement** quand un joueur au sol subit des dégâts ; des soins les remettent à zéro. La mort reste **manuelle**. | Règle 5e courante, évite un oubli. |
| Durée des effets (§ 2.9) | Décompte à chaque tour | Décompte **au début de chaque tour de la créature concernée** ; l'état disparaît à 0. | Correspond à « jusqu'au début de son prochain tour ». |
| Fiches (§ 2.7) | Structure 5e (2024) fixe + champs libres | Livré ainsi. Les fiches sont **au niveau de la campagne** ; **une fiche par monstre** (chaque gobelin a ses PV). Initiative = mod. DEX ; pas d'expertise sur les compétences. | Les PJ passent d'une scène à l'autre ; PV propres à chaque créature. |
| Notes MJ « attachées à un objet » (§ 2.6) | Objet sur la carte | L'objet est **un jeton** (ex. jeton « Coffre ») portant une note ; lecture **au survol** dans la régie. | Pas de nouveau type d'élément à gérer. |
| Seuils des pastilles | Paramétrables | Paramétrables dans **⚙ Réglages** (stockés dans `Campaign.thresholds`). | — |

### 9.2 Choix techniques non prévus

- **Format de données v1 (§ 2.4)** : le plan prévoyait que le format v1 contienne déjà la propriété de calque « bloque la vue » et la vision des personnages. **Non inclus** : ces champs seront ajoutés en v2 sans casser les campagnes existantes (tous les champs sont en `#[serde(default)]`).
- **Calques** : chaque jeton porte l'**index** de son calque (les calques ne contiennent pas les jetons). Supprimer un calque **supprime ses jetons** (Ctrl+Z pour annuler). Les **décors** (v2) sont des jetons « décor » : une image posée sur un calque, déplaçable librement, de largeur réglable en cases, proportions gardées (une ancienne image de calque v1 est convertie au chargement en décor de la taille de la carte).
- **Brouillard** : masque **raster** (≤ 512 px de côté, bords adoucis) recalculé seulement quand les zones ou le pinceau changent, plutôt qu'une géométrie vectorielle.
- **Annuler** : instantanés de la campagne entière (200 niveaux), validés au relâchement de la souris. Limite connue : dans un champ texte, **chaque frappe** est une étape, et Ctrl+Z dans un champ texte n'agit pas sur l'historique.
- **Robustesse des fichiers** : écriture atomique (`.tmp` puis renommage) ; un `campaign.json` illisible n'est **jamais écrasé** ; un fichier sans scène ou sans calque est réparé au chargement ; une image importée **n'écrase jamais** une autre image de même nom (suffixe `-2`).
- **Dépendances** : `eframe` 0.37, `serde` / `serde_json`, `image` (PNG, JPEG, WebP), **`rfd`** (boîtes de dialogue fichiers, non prévu). L'exécutable Linux ne dépend que de la libc.
- **Export (§ 1)** : GitHub Actions — tests sur Linux, Windows et macOS à chaque PR ; un tag `v*` publie Linux x86_64, Windows x86_64 (sans console) et **macOS arm64 uniquement, non signé** (Gatekeeper demande une autorisation au premier lancement ; pas de build Mac Intel).
- **Spike** : `spikes/egui-two-windows/` est conservé pour référence ; il n'est plus utilisé.

## 10. Suite : v2

Objectif de la feuille de route (§ 3) : **vision automatique, initiative automatique, jets cachés MJ.**

> [!NOTE]
> **Une liste de changements à faire** a été relevée par le MJ en testant la v1 (éléments manquants dans l'application). Elle sera détaillée et priorisée au démarrage de la v2, avant les chantiers ci-dessous.

### 10.0 Assets par défaut
> [!NOTE]
> **Retours de test v1 traités** (branche `v2-retours-v1`) : règle automatique pendant le déplacement d'un jeton ; image sur un jeton (portrait rond) ; scènes rangées par **dossiers** (« Session 1 »…) ; **décors** posés dans un calque comme dans un logiciel d'image, déplaçables et redimensionnables ; plus de crash à la suppression d'une scène (supprimer la dernière la remplace par une scène vierge).

- Le dossier `assets/` (fourni par le MJ) contient les ressources graphiques du jeu. **Volonté : les inclure dans l'application**, après un tri, sous forme d'une **liste d'assets proposée par défaut dans le mode Préparation** (le « menu de développement »), en plus des images que le MJ importe lui-même. Usage visé : des **tampons dans l'outil Dessin** pour dessiner des cartes.
- ⚠ **Licences** : plusieurs packs interdisent la redistribution des fichiers bruts ou leur dépôt dans un dépôt public (32rogues, Dark Castle Walls, Dungeon & Castle Mega Props, licence craftpix…). À trancher avant d'embarquer quoi que ce soit.
- À définir en v2 : tri et catégories, droits d'utilisation de chaque asset, manière de les embarquer (dans l'exécutable ou à côté) et de les versionner.

### 10.1 Vision automatique (cœur de la v2)
1. **Format** : ajouter `blocks_view` aux calques et une **portée de vision** (et vision dans le noir) aux fiches ou aux jetons. Rétrocompatible (`serde(default)`).
2. **Calque « solide »** : peindre au pinceau un **masque raster** sur un calque marqué « bloque la vue » (murs, rochers), en réutilisant le principe du masque de brouillard.
3. **Calcul** : au **dépôt d'un jeton** joueur, lancer des rayons depuis le jeton contre le masque solide, dans la limite de sa portée ; la zone vue est ajoutée au brouillard dévoilé (ce qui est vu reste vu, comme le pinceau).
4. **Combinaison** avec le brouillard manuel v1 (zones et pinceau restent disponibles) ; option pour masquer ce qui n'est plus vu « en direct ».
5. Plus tard : murs vectoriels et **portes** (ouvrir / fermer), référence Open-VTT `draw.gd` (`create_or_enable_light`, `create_or_enable_shadow`).

### 10.2 Initiative automatique
- Bouton « Lancer l'initiative » : d20 + bonus d'initiative pour les **monstres / PNJ**, saisie manuelle conservée pour les joueurs ; tri automatique ; départage des égalités.

### 10.3 Jets cachés MJ
- Lanceur de dés dans la régie (notation `1d20+5`, `8d6`…), avantage / désavantage, historique visible du MJ seul ; raccourcis depuis la fiche (sauvegardes, compétences, perception).

### 10.4 Dette à traiter (raccourcis pris en v1)
- **Node.js 20 déprécié dans les workflows** — voir § 11 (prioritaire, avant l'arrêt par GitHub).
- Choix de l'écran joueurs **par nom** au lieu du numéro.
- Annuler : regrouper les frappes d'un même champ texte en une seule étape.
- Déplacer / redimensionner un gabarit déjà tracé ; désactiver l'arrondi à la case.
- Zoom / suivi sur l'écran joueurs pour les grandes cartes.
- Raccourci clavier pour « Tour suivant ».
- Build macOS Intel et signature / notarisation macOS.
- Installer `clippy` en local et l'ajouter à la CI.

La **v3** (perception passive : DD sur les zones, alerte discrète quand un jeton entre) s'appuiera sur les zones et notes de la v1.

## 11. Maintenance : Node.js 20 déprécié dans GitHub Actions

> [!WARNING]
> Lors de la release v1.0.0, GitHub a signalé : *« Node.js 20 is deprecated. The following actions target Node.js 20 but are being forced to run on Node.js 24: `actions/checkout@v4`, `actions/upload-artifact@v4`. »*

- **Aujourd'hui** : rien n'est cassé, les workflows passent (GitHub exécute ces actions sous Node.js 24 d'office).
- **Risque** : quand GitHub retirera complètement Node.js 20, des actions qui ne supportent pas Node.js 24 pourraient échouer et bloquer la CI et les releases.
- **Fichiers concernés** : `.github/workflows/ci.yml` (`actions/checkout@v4`) et `.github/workflows/release.yml` (`actions/checkout@v4`, `actions/upload-artifact@v4`, et à vérifier : `actions/download-artifact@v4`, `dtolnay/rust-toolchain`, `Swatinem/rust-cache@v2`).
- **Correctif** : passer chaque action à sa version majeure qui cible Node.js 24, puis vérifier qu'aucun avertissement ne reste sur une exécution de la CI et sur une release de test.
- Référence : <https://github.blog/changelog/2025-09-19-deprecation-of-node-20-on-github-actions-runners/>

