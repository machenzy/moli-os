# Moli Affichage (télé Android)

Une petite appli Android TV qui montre **un affichage de la maison**
(`#/affichage/<nom>`, voir [`docs/affichage.md`](../../docs/affichage.md)) en
**économiseur d'écran**. Tout se règle dans Moli (`home.json`, section
`displays`) : l'appli ne connaît que l'adresse de Moli et le nom de l'affichage.

- Lecture seule : la page est inerte, et l'économiseur n'est pas interactif (une
  touche de la télécommande le ferme). Le WebView n'ouvre que les pages de Moli :
  pas d'autre site, pas de fichier, aucun pont vers Android.
- S'installe **à côté de Moli TV** (identifiant `org.moli.affichage`) : on choisit
  l'un ou l'autre dans les réglages de l'économiseur.
- Moli injoignable : un message, puis un nouvel essai toutes les 30 s. Rechargée
  toutes les 6 h (nouvelle version du tableau de bord).

## Construire

La CI (`.github/workflows/affichage.yml`) tourne à chaque PR qui touche
`companions/affichage` et à chaque poussée sur `shyrka` qui touche ce dossier (« Run
workflow » n'existe que pour un fichier présent sur la branche par défaut, ici `main`,
miroir de l'amont). GitHub peut suspendre les Actions d'un fork : si rien ne se lance,
les réactiver dans l'onglet Actions. L'APK est au bas de la page de l'exécution
(« Artifacts », `moli-affichage`), pendant 30 jours.
Elle construit un APK debug, et un APK
**signé avec une clé fixe** quand le dépôt a ces secrets (Settings › Secrets and
variables › Actions) :

| Secret | Contenu |
|---|---|
| `AFFICHAGE_KEYSTORE_B64` | le fichier `.jks`, en base64 |
| `AFFICHAGE_KEYSTORE_PASSWORD` | son mot de passe |
| `AFFICHAGE_KEY_ALIAS` | l'alias de la clé |
| `AFFICHAGE_KEY_PASSWORD` | le mot de passe de la clé |

Créer la clé une fois, sur son PC (Java 17), et **la garder** : sans elle, une
nouvelle version ne peut plus remplacer l'appli installée sans tout effacer.

```sh
keytool -genkeypair -v -keystore affichage.jks -alias affichage -keyalg RSA -keysize 4096 -validity 10000
base64 -w0 affichage.jks        # Linux ; sous Windows : [Convert]::ToBase64String([IO.File]::ReadAllBytes("affichage.jks"))
```

Sur son PC : Java 17, Android SDK 34, Gradle 8.10.2, puis `gradle :app:assembleDebug`
(ou `:app:assembleRelease` avec les variables `AFFICHAGE_KEYSTORE`,
`AFFICHAGE_KEYSTORE_PASSWORD`, `AFFICHAGE_KEY_ALIAS`, `AFFICHAGE_KEY_PASSWORD`).

Un APK debug de la CI change de clé à chaque compilation : pour passer d'un APK à
un autre, il faut désinstaller d'abord (`adb uninstall org.moli.affichage`), ce qui
efface le réglage. L'APK signé garde toujours la même clé : ses mises à jour
s'installent par-dessus (`adb install -r app-release.apk`) et le réglage reste.
Gardez une copie de la clé et de son mot de passe hors de ce PC : sans elle, une
nouvelle version ne s'installe plus par-dessus.

## Installer et régler

```sh
adb connect <ip-de-la-télé>:5555
adb install -r app-release.apk
adb shell am start -n org.moli.affichage/.SetupActivity --es baseUrl http://192.168.1.10:8790 --es display tele_cuisine
```

Ou depuis la télé : l'appli « Réglages Moli Affichage » dans la liste des applis,
l'adresse, le nom, **Enregistrer**, **Aperçu**.

L'appli « Moli Affichage » ouvre l'affichage tout de suite, sans attendre
l'économiseur (par exemple à la fin d'un film) ; **Retour** le referme et **OK** ouvre
les réglages (certaines télés ne montrent qu'une icône par appli). Tant qu'elle
n'est pas réglée, elle ouvre les réglages.

Les caméras des pièces protégées ne se montrent qu'à une session humaine. Pour
qu'un affichage les montre : **Réglages Moli Affichage** › « Code de la maison » ›
**Ouvrir la session**. L'appli envoie le code une fois à Moli (`POST /api/session`,
comme le tableau de bord), garde le cookie de session dans son WebView et oublie le
code. La session vaut 30 jours, pour l'adresse de cette télé seulement ; ensuite,
recommencer : la caméra affiche de nouveau « Image indisponible ». Changer le code de
la maison ferme la session.

Choisir l'économiseur : **Réglages de l'économiseur** dans l'appli, ou par adb quand
la télé n'a pas cet écran :

```sh
adb shell settings put secure screensaver_components org.moli.affichage/.DisplayDreamService
```

Retour à Moli TV : `adb shell settings put secure screensaver_components org.moli.tv/.HouseDreamService`.
