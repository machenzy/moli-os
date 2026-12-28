# Onboarding : Dreame

1. Déclarer `kind = "dreame"` (aucune option obligatoire ; `region`, `eu` par défaut ; `poll_secs`, 30 par
   défaut), puis `moli-os check-config`. La clé maître est nécessaire (la session est rangée dans le coffre).
2. La personne donne elle-même son compte Dreamehome au coffre, par un tube, jamais dans une conversation :
   `read -r V; printf %s "$V" | moli-os secrets set dreame username`, puis
   `read -rs V; printf %s "$V" | moli-os secrets set dreame password`.
3. Redémarrer Moli : le robot apparaît, sa carte est sur l'Accueil.
4. Tester à côté du robot : faire sonner, puis comparer l'état et le mode avec l'application.
