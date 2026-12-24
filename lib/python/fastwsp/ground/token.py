"""fastwsp.ground.token: words, sentences and the words of an identifier, as offsets that tile the text.

Implemented: TOKEN-SPAN, as Tokens, words, sentences, check_words and check_sentences; TOKEN-NAMES, as NameRules,
name, name_words and check_name.
"""

from fastwsp._fastwsp import token_check_name as check_name
from fastwsp._fastwsp import token_check_sentences as check_sentences
from fastwsp._fastwsp import token_check_words as check_words
from fastwsp._fastwsp import token_name as name
from fastwsp._fastwsp import token_name_words as name_words
from fastwsp._fastwsp import token_NameRules as NameRules
from fastwsp._fastwsp import token_sentences as sentences
from fastwsp._fastwsp import token_Tokens as Tokens
from fastwsp._fastwsp import token_words as words

__all__ = ["NameRules", "Tokens", "check_name", "check_sentences", "check_words", "name", "name_words", "sentences",
           "words"]
