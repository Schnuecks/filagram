# Fonts

`web/index.html` and `install/index.html` embed small subsets of two fonts as WOFF2 data URIs, so the pages
work without internet access and load nothing from third parties:

* [Doto](https://github.com/google/fonts/tree/main/ofl/doto) (weight 900, round 0): digits for the weight display
* [Chakra Petch](https://github.com/google/fonts/tree/main/ofl/chakrapetch) (SemiBold): headings, labels and buttons

Both are licensed under the SIL Open Font License 1.1, see `OFL-Doto.txt` and `OFL-ChakraPetch.txt`.
