SPACE [ \n\r\t]+
KEY "([^"\\\n\r]|\\.)*"[ \t\n\r]*:
STRING "([^"\\\n\r]|\\.)*"
NUMBER -?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?
BOOL true|false
NULL null
PUNCT [\[{}\],:]
