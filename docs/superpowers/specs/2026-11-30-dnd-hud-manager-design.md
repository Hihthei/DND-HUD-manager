# DND-HUD-manager — Document de conception v1

> Date : 2026-11-30 · Base : rapport de cadrage (`README.md`). Approche A : Rust + egui/eframe 0.37.

## 1. Architecture

Un seul exécutable, un seul état en mémoire, deux fenêtres :

```
main.rs      lancement (dossier de campagne optionnel en argument)
model.rs     données de campagne (serde, sans dépendance egui) + règles pures (accroche, pastilles…)
drawing.rs   dessins à main levée + gabarits de sorts (sans egui)
character.rs fiches 5e (2024), PV, pastilles, états (sans egui)
combat.rs    initiative, tours, rounds (sans egui)
sheet.rs     éditeur de fiche (régie)
fog.rs       zones de salle + masque de brouillard (sans egui)
storage.rs   dossier de campagne : campaign.json + images/ ; écriture atomique
render.rs    dessin d'une scène (partagé régie / joueurs, filtré par `gm: bool`)
app.rs       régie (fenêtre principale) + écran joueurs (`show_viewport_immediate`)
```

- La fenêtre joueurs n'a **aucun état propre** : elle redessine la scène en direct (ou l'instantané figé) avec `gm = false`. Un élément `hidden` n'y est jamais dessiné.
- Le modèle utilise des types simples (`[f32; 2]`, `[u8; 3]`) pour rester testable et sérialisable sans egui.

## 2. Stockage

Dossier de campagne lisible et versionnable :

```
MaCampagne/
├── campaign.json   (toute la campagne, JSON indenté)
└── images/         (images importées, copiées ici ; chemins relatifs dans le JSON)
```

- Champs nouveaux toujours en `#[serde(default)]` → les anciennes campagnes restent lisibles.
- **Sauvegarde automatique** à chaque modification validée (relâchement de la souris / saisie), écriture `campaign.json.tmp` puis renommage (pas de fichier tronqué en cas de coupure).

## 3. Annuler / rétablir

Historique par instantanés de la campagne entière (Ctrl+Z / Ctrl+Y, 200 niveaux). Un instantané est pris quand l'état a changé et qu'aucun bouton de souris n'est enfoncé (un glisser-déposer = une seule étape).

## 4. Modes

- **Préparation** : édition seule, pas de fenêtre joueurs. Les éléments ajoutés sont visibles par défaut.
- **Session** : ouvre l'écran joueurs. La régie édite la scène en direct ; tout élément **ajouté naît masqué** (règle « Studio OBS »). Écran noir, figer, plein écran sur l'écran n° X.

## 5. Réponses aux questions ouvertes du cadrage

| Question | Décision v1 |
|---|---|
| Fiche personnage | Structure 5e (2024) fixe + champs libres. |
| Gabarits de sorts | Cercle (rayon), cône (longueur = largeur à l'extrémité), ligne (longueur × largeur), cube (côté). **Visibles des joueurs par défaut** (ce sont des « dessins de zone », §2.2 du cadrage), masquables. |
| Transition entre scènes | Coupe sèche. |
| Choix du moniteur | Index numérique (egui n'expose pas la liste des écrans). Évolution : lister les moniteurs via winit. |
| Aperçu « scène suivante » | Rendu en vue joueurs de l'état actuel de la scène suivante, mis à jour en direct. |

## 6. Jalons v1

| Jalon | Contenu |
|---|---|
| **M1 Fondations** | Modèle + stockage + autosave + undo ; scènes image/carte ; import d'image ; grille auto (px/case, m/case) ; jetons glisser-déposer avec accroche ; masqué par défaut en session ; écran joueurs, écran noir, figer, plein écran ; liste de scènes, direct + aperçu suivante. |
| **M2 Calques & brouillard** | Calques (visible MJ / visible joueurs, image de décor) ; zones de salle polygonales ; brouillard manuel révélé par zone + pinceau ; zoom/déplacement de la vue régie. |
| **M3 Outils de table** | Règle de mesure ; dessin main levée ; gabarits ; ping. |
| **M4 Combat** | Fiches 5e + inventaire ; initiative manuelle ; pastilles d'état (seuils réglables) ; jets contre la mort ; états sur jetons ; rounds + durées d'effets. |
| **M5 Notes MJ & finitions** | Notes sur objets et zones ; réglages ; export multiplateforme. |

## 7. Décisions du jalon M2

- **Calques** : liste ordonnée par scène (toujours ≥ 1). Chaque jeton porte l'index de son calque ; déplacer ou supprimer un calque remet les index à jour (supprimer un calque supprime ses jetons, comme un logiciel d'image — Ctrl+Z en cas d'erreur). Un calque peut porter une **image de décor** couvrant toute la carte (changement de terrain préparé, masqué jusqu'à révélation).
- Un jeton est visible des joueurs si **ni lui ni son calque** ne sont masqués. Un calque créé en session naît masqué pour les joueurs.
- La propriété « bloque la vue » (v2) n'est pas encore dans le format : l'ajouter plus tard est rétrocompatible (`serde(default)`).
- **Brouillard** : masque raster (≤ 512 px de côté, filtrage linéaire = bords adoucis) recalculé seulement quand zones / pinceau changent. Opaque côté joueurs, semi-transparent côté régie. Dessiné au-dessus des jetons : un jeton dans le noir reste invisible.
- **Outils de la régie** : Jetons (glisser, clic droit = ajouter), Zone (clics = sommets, clic droit / Entrée = fermer, Échap = annuler), Brouillard (clic dans une zone = dévoiler / recouvrir, glisser = pinceau). Molette = zoom sous le curseur, clic molette = déplacer. L'écran joueurs montre toujours la carte entière.
- Un fichier édité à la main sans scène ou sans calque est réparé au chargement.

## 8. Décisions du jalon M3

- **Règle** : extrémités accrochées au centre des cases, distance 5e (une diagonale = une case), affichée en mètres et en cases. Non sauvegardée. **Masquée chez les joueurs par défaut** (mesurer vers un ennemi masqué trahirait sa position) ; case « Visible des joueurs » en session.
- **Dessins** (`Scene::drawings`) : main levée, cercle (rayon), cône (largeur = longueur), ligne (1 case de large), cube (carré aligné sur la grille). Tailles des gabarits arrondies à la case (au moins une). Visibles des joueurs par défaut, masquables ; dessinés au-dessus des jetons et sous le brouillard. Un tracé = une étape d'annulation.
- **Ping** : clic avec l'outil Ping, ondes animées 2 s sur les deux écrans. Non sauvegardé.
- Écran joueurs **figé** : ni règle ni ping n'y passent.

## 9. Décisions du jalon M4

- **Fiches** au niveau de la campagne (partagées entre scènes), identifiant stable ; un jeton peut être lié à une fiche (il en prend le nom, les PV et la pastille). Structure 5e (2024) fixe : CA, PV / max / temporaires, vitesse (m), maîtrise, 6 caractéristiques + sauvegardes, 18 compétences, perception passive, initiative (mod. DEX), inventaire, champs libres, notes.
- Un monstre = une fiche par créature (PV propres). « Dupliquer » sur un jeton de monstre copie aussi la fiche (PV pleins, sans états).
- **PV** : saisie « -7 » (les PV temporaires absorbent d'abord), « +3 », « 12 ». Un personnage joueur au sol qui subit des dégâts rate un jet contre la mort ; des soins remettent les jets à zéro. **La mort reste une décision du MJ.**
- **Pastilles** : vert ≥ 75 %, orange ≥ 25 %, rouge > 0, gris = 0 PV, noir = mort ; seuils réglables (enregistrés dans la campagne). Les joueurs ne voient jamais de PV chiffrés ; la régie les voit sous chaque jeton.
- **Initiative** saisie à la main, « Trier » garde le tour en cours ; « Tour suivant » passe au round suivant en fin de liste.
- **États** : liste 5e + concentration + texte libre, visibles des joueurs par défaut (case à décocher). Une durée en tours est décomptée **au début de chaque tour de la créature** ; l'état disparaît à 0.
- **Écran joueurs** : encadré d'initiative (round, tour en cours, pastilles, états publics, jets contre la mort des joueurs au sol). Une créature n'y figure que si l'un de ses jetons leur est visible dans la scène en direct ; s'il n'en reste aucune, l'encadré n'est pas affiché (une embuscade ne se trahit pas). « Figer » fige aussi fiches et initiative.

## 10. Décisions du jalon M5

- **Notes MJ** sur les jetons (« ce coffre contient… ») et les zones de salle (trouvailles possibles). Jamais dessinées côté joueurs. En régie : repère 📝 sur le jeton / la zone, et l'encadré de la note s'affiche **au survol** (jeton prioritaire sur la zone) pour la lire à voix haute.
- **Réglages** (`Campaign::settings`, fenêtre ⚙) : unité de distance (m / ft, utilisée par la grille, la règle et les gabarits ; le champ JSON garde son nom historique `meters_per_cell`), grille des nouvelles scènes, seuils des pastilles (sortis du panneau de combat), écran joueurs et plein écran à l'ouverture de la session, règle visible des joueurs par défaut.
- **Import d'images** : une image de même nom mais de contenu différent n'est plus jamais écrasée (suffixe `-2`, `-3`…) ; une image identique est réutilisée.
- **Export** : CI GitHub (tests sur Linux, Windows, macOS à chaque PR) ; un tag `v*` publie une release avec les exécutables Linux x86_64 (`.tar.gz`), Windows x86_64 (`.zip`, sans console) et macOS arm64 (`.tar.gz`, non signé : Gatekeeper demandera une autorisation). L'exécutable Linux ne dépend que de la libc (fenêtrage et GPU chargés à l'exécution).
