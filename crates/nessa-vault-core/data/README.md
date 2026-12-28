# Common short codes

`common-codes.txt` holds four- to fourteen-character codes and passwords people
pick first: years, keypad shapes, repeated pairs and the usual words. It was
written for this repository. Repeats and runs such as 1111 and 1234 are caught by
the rule in `protection.rs`, not by the list. Longer passwords are checked
against `nessa-vault/data/common-passphrases.txt`.
