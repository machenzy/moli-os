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
      "cards": ["weather", { "card": "energy", "size": "wide" }, "outside", "custom:entrees"],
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
| `cards` | les cartes de l'Accueil, par leur nom (`weather`, `energy`, `outside`, `climate`, `warmth`, `charts`, `doorbell`, `custom:<id>`…), dans cet ordre ; une carte que la maison n'a pas est ignorée | aucune |
| `cards[].size` | `small` (une colonne), `wide` (toute la ligne), `tall` (deux lignes), `large` (les deux) | `wide` pour les grandes cartes de l'Accueil, sinon `small` |
| `announcements` | le dernier message de Moli à toute la maison, en bas | `false` |
| `slideshow.enabled` | diaporama à gauche | `false` |
| `slideshow.title` | titre affiché sur les photos, vide pour aucun | vide |
| `slideshow.mode` | `single` (une photo à la fois) ou `mosaic` (une à trois photos composées) | `mosaic` |
| `slideshow.seconds` | durée de chaque photo (5 à 3 600) | 30 |
| `slideshow.shuffle` | ordre aléatoire | `false` |
| `slideshow.size` | part de la largeur : `small` (40 %), `medium` (50 %), `large` (60 %) | `large` |
| `slideshow.source` | adresse d'un service photos sur le réseau de la maison, qui sert `photos.json` (`{ "photos": ["/a.jpg", …] }`) avec l'en-tête CORS ; sinon celle donnée à l'écran par `&photos=` | aucune |

Le nom d'un affichage : lettres, chiffres, `_` et `-`. `#/affichage` sans nom
ouvre le premier par ordre alphabétique.

Les réglages d'écran habituels s'ajoutent à l'adresse : `&veille=10&presence=…`
met l'écran au noir quand personne n'est là.

## Ce qui n'y est pas

- Le panneau de l'alarme (c'est une commande) ; ses alertes restent dans les pastilles.
- Les boutons des cartes restent visibles mais ne répondent pas (page `inert`).
