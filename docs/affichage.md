# Affichages : un écran que personne ne touche

Un **affichage** est une page en plein écran pour une télé en économiseur
d'écran, une tablette murale ou un vieux portable : `#/affichage/<nom>`. Il est
**en lecture seule** : rien ne s'y clique, aucune commande ne part de l'écran.

```
┌──────────────────────┬───────────────────────────┐
│                      │ Bonjour        23:39      │  en-tête : bonjour, date, heure
│                      │ jeudi 17 décembre         │
│      Diaporama       ├───────────────────────────┤
│   (si `enabled`)     │ alertes (pastilles)       │
│                      ├─────────────┬─────────────┤
│                      │   cartes de l'Accueil     │  `small`, `wide`, `tall`, `large`
│                      ├─────────────┴─────────────┤
│                      │ annonces de Moli          │  si `announcements`
└──────────────────────┴───────────────────────────┘
```

Sans diaporama, la colonne de droite prend toute la largeur.

## Réglage dans `home.json`

```json
{
  "displays": {
    "tele_cuisine": {
      "theme": "auto",
      "scale": "auto",
      "header": { "date": true, "greeting": true, "clock": true },
      "alerts": true,
      "cards": ["weather", { "card": "plan", "view": "top" }, "outside", "custom:entrees"],
      "announcements": true,
      "slideshow": {
        "enabled": true,
        "title": "",
        "mode": "single",
        "seconds": 30,
        "shuffle": true,
        "size": "large",
        "source": "http://192.168.1.20:8797"
      }
    }
  }
}
```

| Clé | Valeurs | Par défaut |
|---|---|---|
| `theme` | `auto` (suit le jour et la nuit de la maison), `day`, `night` | `auto` |
| `scale` | `"auto"` : la page dessinée comme sur un écran de 1920 px de large, quelle que soit sa taille (une télé qui annonce 960 px : 0,5) ; ou un nombre de 0,3 à 2 pour agrandir ou réduire la colonne de droite | 1 |
| `header.date`, `.greeting`, `.clock` | afficher ou non chaque élément de l'en-tête | tous affichés |
| `alerts` | les pastilles d'alerte de l'Accueil (porte, fumée, piles…) | `true` |
| `cards` | les cartes de l'Accueil, par leur nom (`weather`, `energy`, `outside`, `climate`, `warmth`, `charts`, `doorbell`, `custom:<id>`…) ou le plan de la maison (`plan`), dans cet ordre ; une carte que la maison n'a pas est ignorée | aucune |
| `cards[].size` | `small` (une colonne), `wide` (toute la ligne), `tall` (deux lignes), `large` (les deux) | `wide` pour les grandes cartes de l'Accueil, sinon `small` |
| `cards[].layer` (carte `plan`) | ce que montre le plan : `essentiel` (températures, pièces éclairées, ce qui est ouvert), `temperature`, `lumieres`, `ouvertures` ou `tout` | `essentiel` |
| `cards[].view` (carte `plan`) | `3d` ou `top` (vu du dessus) | `3d` |
| `announcements` | le dernier message de Moli à toute la maison, ou la dernière phrase dite à voix haute par une enceinte, en bas, pendant 10 minutes | `false` |
| `slideshow.enabled` | diaporama à gauche | `false` |
| `slideshow.title` | titre affiché sur les photos, vide pour aucun | vide |
| `slideshow.mode` | `single` (une photo à la fois) ou `mosaic` (une à trois photos composées) | `mosaic` |
| `slideshow.seconds` | durée de chaque photo (5 à 3 600) | 30 |
| `slideshow.shuffle` | ordre aléatoire | `false` |
| `slideshow.size` | part de la largeur : `small` (40 %), `medium` (50 %), `large` (60 %) | `large` |
| `slideshow.source` | `"moli"` : les photos d'un dossier que Moli sert lui-même (voir plus bas) ; ou l'adresse d'un service photos sur le réseau de la maison, qui sert `photos.json` (`{ "photos": ["/a.jpg", …] }`) avec l'en-tête CORS ; sinon celle donnée à l'écran par `&photos=` | aucune |

Les cartes prennent la hauteur qui reste sous l'en-tête et les alertes, au-dessus des
annonces : un affichage ne défile pas. Une caméra montre son image entière dans la
hauteur que lui donnent les autres cartes de sa ligne.

La carte `plan` montre le premier étage dessiné de la page Plan, en habillage « Épuré ».
Elle ne pose un jeton que sur ce qui parle : une lampe allumée, une porte ouverte, une
alerte. Un volet baissé se voit dans sa fenêtre. Un plan modifié arrive en dix minutes.

Le nom d'un affichage : lettres, chiffres, `_` et `-`. `#/affichage` sans nom
ouvre le premier par ordre alphabétique.

Les réglages d'écran habituels s'ajoutent à l'adresse : `&veille=10&presence=…`
met l'écran au noir quand personne n'est là.

## Photos servies par Moli (`slideshow.source: "moli"`)

Moli sert les photos d'un dossier monté en lecture seule dans son conteneur : `/photos`,
ou le chemin de la variable `MOLI_AFFICHAGE_PHOTOS`. Il y cherche les `.jpg`, `.jpeg`,
`.png` et `.webp` (sous-dossiers compris, sans les dossiers cachés ni `@eaDir` ou
`#recycle` d'un NAS), relit la liste toutes les dix minutes, et envoie chaque photo
tournée selon son EXIF et réduite à 1920 × 1080 au plus. La copie réduite est gardée
dans `<données>/cache/affichage/` (les 1 500 plus récentes). Les photos HEIC (iPhone) ne
sont pas lues, ni celles de plus de 40 Mo ou de 52 millions de pixels.

Réduire une photo de téléphone demande de 50 à 160 Mo de mémoire, le temps de le faire :
la limite de 128 Mo du `compose.yaml` ne suffit pas. Donnez-en plus au conteneur.

```yaml
# compose : un partage du NAS déjà monté sur la machine, en lecture seule
    volumes:
      - /mnt/photos:/photos:ro
    mem_limit: 512m
```

Pour la maison seulement (réseau de la maison ou Access), jamais pour un invité.

## Alertes de la maison (`alerts`, `battery_warning`)

Les pastilles d'alerte (sur l'Accueil et sur chaque affichage) disent d'office
la fumée, l'eau, les piles faibles, les demandes en attente… La maison peut y
ajouter les siennes, sur n'importe quel point d'un appareil, une aide comprise.
Une alerte se montre tant que sa condition tient, puis s'efface.

```json
{
  "battery_warning": 25,
  "alerts": [
    { "id": "z2m:0x…", "point": "contact", "is": false, "text": "{name} ouverte", "icon": "door-open" },
    { "id": "maison:mode_canicule", "point": "on", "is": true, "text": "Mode canicule actif", "icon": "sun" },
    { "id": [{ "id": "maison:volet_a_auto", "name": "Cuisine" }, { "id": "maison:volet_b_auto", "name": "Salon" }],
      "point": "on", "is": true, "group": true, "text": "Volets fermés auto : {names}", "icon": "shutter", "tone": "cool" },
    { "id": [{ "id": "z2m:0x…", "name": "Cuisine" }], "point": "temperature",
      "above": "maison:seuil_temperature_interieure/value", "text": "Chaud en {name} : {value} °C", "icon": "thermometer" },
    { "id": { "id": "z2m:0x…", "name": "Ficus" }, "point": "soil_moisture",
      "below": "z2m:0x…/soil_warning", "text": "{name} à arroser ({value} %)", "icon": "sprout", "tone": "cool" }
  ]
}
```

| Clé | Valeurs | Par défaut |
|---|---|---|
| `id` | un appareil, une liste d'appareils (chacun un id, ou `{ "id", "name" }` pour un nom plus court), ou `"*"` pour tous les appareils qui ont ce point | obligatoire |
| `point` | le point lu (`contact`, `on`, `temperature`…) | obligatoire |
| `is`, `above`, `below` | une seule condition : égal à, au-dessus de, en dessous de ; `above` et `below` prennent un nombre ou `"<appareil>/<point>"` pour suivre une aide ou le seuil du capteur | obligatoire |
| `group` | `true` : une seule pastille pour tous les appareils concernés (`{names}`, `{count}`) ; sinon une par appareil (`{name}`, `{value}`, et tout autre point du même appareil par sa clé, comme `{detail}`) | `false` |
| `text` | le texte de la pastille | le nom de l'appareil |
| `icon` | une icône du tableau de bord (`door-open`, `sun`, `thermometer`, `humidity`, `sprout`, `shutter`, `moon`…) | `alert` |
| `tone` | `warm`, `cool` ou `alert` | `warm` |
| `href` | la page ouverte d'un toucher sur l'Accueil (`#/pieces`…) | aucune |
| `battery_warning` | la pastille des piles parle dès ce pourcentage, plutôt qu'à 15 % ou quand le capteur se dit faible (jamais pour un téléphone) | aucun |

Un appareil injoignable, ou qui n'a encore rien dit, ne déclenche rien.

## Ce qui n'y est pas

- Le panneau de l'alarme (c'est une commande) ; ses alertes restent dans les pastilles.
- Les boutons des cartes restent visibles mais ne répondent pas (page `inert`).
