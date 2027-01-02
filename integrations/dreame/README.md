# Aspirateurs robots Dreame

- Par le **cloud Dreamehome**, celui de l'application : une fois appairés avec elle, ces robots n'ont pas
  d'interface locale. Dépendant d'Internet et de Dreame, qui ne publie pas cette API et peut la changer.
  Un robot que [Valetudo](https://valetudo.cloud) prend en charge gagne à passer par le pilote `valetudo`, local.
- **Compte** : adresse et mot de passe Dreamehome donnés une fois au coffre ; le pilote en tire une session,
  la range dans le coffre et oublie les deux. La session (deux heures) se renouvelle seule. Un compte créé avec
  Google ou Apple doit d'abord recevoir un mot de passe dans l'application.
- **Relève** toutes les 30 s (`poll_secs`), et 4 s après un ordre ; les consommables toutes les heures. Le temps
  réel de Dreame (MQTT) présente un certificat autosigné : Moli ne lui confie pas le jeton du compte.
- **Ordres** : démarrer, pause, reprendre, arrêter, retour à la base, faire sonner, vider le bac à la station,
  aspiration, mode de nettoyage. Un ordre n'est jamais envoyé deux fois : quand le cloud ne confirme pas,
  Moli dit que le résultat est inconnu.
- **Mode** : seulement pour les modèles dont le codage est connu (`LIFTING` dans `src/robot.rs`). Choisir un mode
  éteint CleanGenius, qui sinon décide seul.
- **Pas encore** : carte, pièces et zones, lavage ou séchage des serpillières à la demande, débit d'eau.
- `fixtures/` : reconstituées d'après une lecture réelle et les projets cités dans `integration.toml`.
- **Vérifié** sur un L10s Ultra Gen 2 (`r2469a`, 4.3.9_1642, région `eu`, décembre 2026) : connexion,
  renouvellement, liste, état, consommables, faire sonner, vider le bac, les trois modes, démarrer, pause,
  reprendre, retour à la base, un robot soulevé et un plateau de lavage
  à nettoyer signalés, des sessions complètes. **Pas encore vérifié** : d'autres modèles.
- **Aspirer puis laver** : la surface et la durée repartent de zéro au lavage, et `clean` passe à faux environ
  une minute entre les deux, le temps que le robot passe à sa station.
