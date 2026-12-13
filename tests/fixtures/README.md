# Mails de test

Mails `.eml` **anonymisés** : expéditeurs, destinataires, noms de services,
adresses et numéros sont fictifs (domaines `example.*`, plages IP de
documentation). Seules les mises en forme reprennent celles de vrais mails de
vérification.

- `with-code/` : un code doit être copié.
- `without-code/` : rien ne doit être copié (commandes, promos, alertes,
  invitations, relevés…).

Chaque fichier porte l'en-tête `X-Blink-Expected` : le code attendu, ou `none`.

Pour ajouter un vrai mail, enregistre-le, remplace toute donnée personnelle
(adresses, noms, numéros, liens, identifiants) puis vérifie-le avec
`blink test <fichier.eml>` avant de le committer.
